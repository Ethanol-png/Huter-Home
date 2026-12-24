//! The service's rules, on a pretend PC and a pretend pipe.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hu_core::UndoRecord;
use hu_fix::{About, Action, Actions, Approval, Engine, Journal, Look, Problem, Reach, Tell};
use hu_ipc::caller::{Caller, Rights, Verdict, Way};
use hu_ipc::{MAX_REQUEST, Reply, Request, Service, Ticket, VERSION, ask, serve};
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};

const APP: Caller = Caller { rights: Rights::Administrator, signed_in: true };
const CHILD: Caller = Caller { rights: Rights::Standard, signed_in: true };
const PROMPT: Caller = Caller { rights: Rights::Elevated, signed_in: true };
const SOMEONE_ELSE: Caller = Caller { rights: Rights::Administrator, signed_in: false };

/// One switch, with a different rule for approval in each of three actions.
struct Switch<const N: usize>(Arc<AtomicBool>);

const NAMES: [&str; 3] = ["test.always", "test.protect", "test.harmless"];
const RULES: [Approval; 3] = [Approval::Always, Approval::ToUndo, Approval::Never];

impl<const N: usize> Action for Switch<N> {
    const NAME: &'static str = NAMES[N];
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = bool;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About { approval: RULES[N], ..About::protective("test.done") })
    }
    fn read(&self, (): &()) -> Result<bool, Problem> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn is_done(&self, (): &(), on: &bool) -> bool {
        *on
    }
    fn apply(&self, (): &(), _: &bool) -> Result<(), Problem> {
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn restore(&self, (): &(), before: &bool) -> Result<(), Problem> {
        self.0.store(*before, Ordering::SeqCst);
        Ok(())
    }
}

/// Takes a while, and says how far it is.
struct Slow(Arc<AtomicBool>);

impl Action for Slow {
    const NAME: &'static str = "test.slow";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = bool;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About::protective("test.done"))
    }
    fn read(&self, (): &()) -> Result<bool, Problem> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn is_done(&self, (): &(), on: &bool) -> bool {
        *on
    }
    fn apply(&self, (): &(), before: &bool) -> Result<(), Problem> {
        self.apply_telling(&(), before, &|_| ())
    }
    fn apply_telling(&self, (): &(), _: &bool, tell: Tell<'_>) -> Result<(), Problem> {
        for done in [0.25, 0.75] {
            tell(Some(done));
            std::thread::sleep(Duration::from_millis(500));
        }
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn restore(&self, (): &(), before: &bool) -> Result<(), Problem> {
        self.0.store(*before, Ordering::SeqCst);
        Ok(())
    }
}

struct Breaks;

impl Look for Breaks {
    const NAME: &'static str = "test.breaks";
    type Params = ();
    type Answer = ();

    fn look(&self, (): &()) -> Result<(), Problem> {
        panic!("a mistake in a module")
    }
}

#[derive(Clone)]
struct Pc {
    on: Arc<AtomicBool>,
    service: Arc<Service>,
    _folder: Arc<TempDir>,
}

impl Pc {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let on = Arc::new(AtomicBool::new(false));
        let actions = Actions::new()
            .with(Switch::<0>(on.clone()))
            .with(Switch::<1>(on.clone()))
            .with(Switch::<2>(on.clone()))
            .with(Slow(on.clone()))
            .with_look(Breaks);
        let engine = Engine::new(actions, Journal::open(folder.path()).unwrap());
        Self { on, service: Arc::new(Service::new(engine, "1.2.3")), _folder: Arc::new(folder) }
    }

    fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    fn connect(&self, caller: Caller) -> DuplexStream {
        let (app, pipe) = duplex(4096);
        let service = Arc::clone(&self.service);
        tokio::spawn(async move {
            let _ = serve(&service, pipe, |_| Ok(caller)).await;
        });
        app
    }

    /// Asks as someone who says no to every prompt.
    async fn ask(&self, caller: Caller, request: Request) -> Result<Reply, Problem> {
        ask(self.connect(caller), &request, async |_| Err(Problem::NotApproved), &|_| ()).await
    }

    /// Asks as someone who says yes to the prompt.
    async fn ask_and_approve(&self, caller: Caller, request: Request) -> Result<Reply, Problem> {
        let approve = async |ticket| self.ask(PROMPT, Request::Approve { ticket }).await.map(drop);
        ask(self.connect(caller), &request, approve, &|_| ()).await
    }

    async fn turned_on(&self) -> UndoRecord {
        match self.ask(PROMPT, apply("test.protect")).await {
            Ok(Reply::Applied(Some(record))) => *record,
            other => panic!("{other:?}"),
        }
    }
}

fn apply(action: &str) -> Request {
    Request::Apply { action: action.into(), params: Value::Null, finding: "test.finding".into() }
}

fn undo(change: &str) -> Request {
    Request::Undo { change: change.into(), anyway: false }
}

#[test]
fn who_may_change_what() {
    use Approval::{Always, Never, ToUndo};
    use Verdict::{Allow, Ask, Refuse};
    for (caller, expected) in [
        //              Always          ToUndo          Never
        //              apply  undo     apply  undo     apply  undo
        (APP, [Ask, Ask, Allow, Ask, Allow, Allow]),
        (CHILD, [Ask, Ask, Ask, Ask, Ask, Ask]),
        (PROMPT, [Allow; 6]),
        (SOMEONE_ELSE, [Refuse; 6]),
        (Caller { rights: Rights::Standard, signed_in: false }, [Refuse; 6]),
    ] {
        let got = [Always, ToUndo, Never]
            .into_iter()
            .flat_map(|rule| [Way::Apply, Way::Undo].map(|way| caller.may_change(rule, way)))
            .collect::<Vec<_>>();
        assert_eq!(got, expected, "{caller:?}");
        assert_eq!(caller.may_approve(), caller.rights == Rights::Elevated);
    }
}

#[tokio::test]
async fn the_app_can_switch_protection_on_without_a_prompt() {
    let pc = Pc::new();
    let reply = pc.ask(APP, apply("test.protect")).await.unwrap();
    assert!(matches!(reply, Reply::Applied(Some(record)) if record.finding_id == "test.finding"));
    assert!(pc.is_on());
    assert_eq!(pc.ask(APP, apply("test.protect")).await, Ok(Reply::Applied(None)));
}

#[tokio::test]
async fn a_program_of_another_user_is_refused() {
    let pc = Pc::new();
    let record = pc.turned_on().await;
    for request in [
        Request::Status,
        Request::History,
        apply("test.harmless"),
        undo(&record.id),
        Request::UndoMany { changes: vec![record.id.clone()], anyway: false },
        Request::Look { name: "test.breaks".into(), params: Value::Null },
    ] {
        assert_eq!(pc.ask(SOMEONE_ELSE, request.clone()).await, Err(Problem::NotAllowed));
    }
    assert!(pc.is_on());
}

#[tokio::test]
async fn switching_protection_off_again_needs_a_yes() {
    let pc = Pc::new();
    let record = pc.turned_on().await;
    assert_eq!(pc.ask(APP, undo(&record.id)).await, Err(Problem::NotApproved));
    assert!(pc.is_on());
    let reply = pc.ask_and_approve(APP, undo(&record.id)).await.unwrap();
    assert!(matches!(reply, Reply::Undone(undone) if undone.id == record.id));
    assert!(!pc.is_on());
    assert_eq!(pc.ask(APP, undo(&record.id)).await, Err(Problem::TooLate), "asks for nothing");
}

#[tokio::test]
async fn several_changes_are_undone_with_one_question() {
    let pc = Pc::new();
    let first = pc.turned_on().await;
    pc.on.store(false, Ordering::SeqCst);
    let second = pc.turned_on().await;
    let request = Request::UndoMany {
        changes: vec![second.id.clone(), "no-such-change".into(), first.id.clone()],
        anyway: true,
    };

    assert_eq!(pc.ask(APP, request.clone()).await, Err(Problem::NotApproved));
    assert!(pc.is_on(), "a no undoes none of them");

    let asked = AtomicUsize::new(0);
    let approve = async |ticket| {
        asked.fetch_add(1, Ordering::SeqCst);
        pc.ask(PROMPT, Request::Approve { ticket }).await.map(drop)
    };
    let reply = ask(pc.connect(APP), &request, approve, &|_| ()).await.unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    let Reply::UndoneMany(done) = reply else { panic!("{reply:?}") };
    let ids: Vec<_> = done.iter().map(|one| one.as_ref().map(|record| &record.id).ok()).collect();
    assert_eq!(ids, [Some(&second.id), None, Some(&first.id)]);
    assert!(!pc.is_on());

    // Nothing is left to undo, so nobody is asked.
    let reply = pc.ask(APP, request).await.unwrap();
    assert!(matches!(reply, Reply::UndoneMany(done) if done.iter().all(Result::is_err)));
}

#[tokio::test]
async fn a_standard_account_needs_an_administrator() {
    let pc = Pc::new();
    for action in NAMES {
        assert_eq!(pc.ask(CHILD, apply(action)).await, Err(Problem::NotApproved), "{action}");
    }
    assert!(!pc.is_on());
    assert!(pc.ask_and_approve(CHILD, apply("test.protect")).await.is_ok());
    assert!(pc.is_on());
}

/// Sends a request and returns the open connection with the ticket it got.
async fn waiting(pc: &Pc, request: &Request) -> (DuplexStream, Ticket) {
    let mut app = pc.connect(APP);
    send(&mut app, &serde_json::to_vec(request).unwrap()).await;
    match receive(&mut app).await {
        Reply::NeedsApproval(ticket) => (app, ticket),
        other => panic!("{other:?}"),
    }
}

async fn send(stream: &mut DuplexStream, json: &[u8]) {
    stream.write_u32_le(json.len() as u32).await.unwrap();
    stream.write_all(json).await.unwrap();
}

async fn receive(stream: &mut DuplexStream) -> Reply {
    let mut bytes = vec![0; stream.read_u32_le().await.unwrap() as usize];
    stream.read_exact(&mut bytes).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn only_the_prompt_can_approve_and_only_once() {
    let pc = Pc::new();
    let (mut app, ticket) = waiting(&pc, &apply("test.always")).await;
    for caller in [APP, CHILD, SOMEONE_ELSE] {
        let approve = Request::Approve { ticket: ticket.clone() };
        assert_eq!(pc.ask(caller, approve).await, Err(Problem::NotAllowed));
    }
    let guess = Ticket::try_from("0".repeat(32)).unwrap();
    assert_eq!(pc.ask(PROMPT, Request::Approve { ticket: guess }).await, Err(Problem::TooLate));
    assert!(!pc.is_on());

    let approve = Request::Approve { ticket };
    assert_eq!(pc.ask(PROMPT, approve.clone()).await, Ok(Reply::Approved));
    assert_eq!(receive(&mut app).await, Reply::Approved);
    assert!(matches!(receive(&mut app).await, Reply::Applied(Some(_))));
    assert!(pc.is_on());
    assert_eq!(pc.ask(PROMPT, approve).await, Err(Problem::TooLate));
}

#[tokio::test]
async fn a_request_dies_with_its_connection() {
    let pc = Pc::new();
    let (app, ticket) = waiting(&pc, &apply("test.always")).await;
    drop(app);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(pc.ask(PROMPT, Request::Approve { ticket }).await, Err(Problem::TooLate));
    assert!(!pc.is_on());
}

#[tokio::test(start_paused = true)]
async fn a_prompt_nobody_answers_runs_out() {
    let pc = Pc::new();
    let (mut app, ticket) = waiting(&pc, &apply("test.always")).await;
    assert_eq!(receive(&mut app).await, Reply::Problem(Problem::NotApproved));
    assert_eq!(pc.ask(PROMPT, Request::Approve { ticket }).await, Err(Problem::TooLate));
    assert!(!pc.is_on());
}

#[tokio::test]
async fn prompts_cant_pile_up() {
    let pc = Pc::new();
    let mut open = Vec::new();
    for _ in 0..8 {
        open.push(waiting(&pc, &apply("test.always")).await);
    }
    let result = pc.ask(APP, apply("test.always")).await;
    assert!(matches!(result, Err(Problem::Failed { .. })), "{result:?}");
    // Changes that need no prompt still work.
    assert!(pc.ask(APP, apply("test.protect")).await.is_ok());
}

#[tokio::test]
async fn the_history_keeps_the_old_state_to_itself() {
    let pc = Pc::new();
    let record = pc.turned_on().await;
    assert_eq!(record.before, Value::Null);
    let Ok(Reply::History(history)) = pc.ask(APP, Request::History).await else { panic!() };
    assert_eq!(history, [record]);
}

#[tokio::test]
async fn a_mistake_in_a_module_doesnt_stop_the_service() {
    let pc = Pc::new();
    let look = Request::Look { name: "test.breaks".into(), params: Value::Null };
    assert!(matches!(pc.ask(APP, look).await, Err(Problem::Failed { .. })));
    let Ok(Reply::Status(status)) = pc.ask(APP, Request::Status).await else { panic!() };
    assert_eq!((status.version.as_str(), status.protocol), ("1.2.3", VERSION));
}

#[tokio::test]
async fn anything_unexpected_is_refused() {
    let pc = Pc::new();
    for text in [
        "",
        "null",
        "\"stop\"",
        r#"{"apply":{"action":"test.harmless","params":null}}"#,
        r#"{"apply":{"action":"test.harmless","params":null,"finding":"","approved":true}}"#,
        r#"{"apply":{"action":"test.harmless","params":{"extra":1},"finding":""}}"#,
        r#"{"apply":{"action":"test.harmless","params":null,"finding":"a\nb"}}"#,
        r#"{"apply":{"action":"cmd.exe","params":null,"finding":""}}"#,
        r#"{"run":{"command":"cmd.exe"}}"#,
        r#"{"undo":{"change":"..\\..\\secret","anyway":true}}"#,
        r#"{"approve":{"ticket":"zz"}}"#,
    ] {
        let mut app = pc.connect(PROMPT);
        send(&mut app, text.as_bytes()).await;
        let reply = receive(&mut app).await;
        assert!(matches!(reply, Reply::Problem(Problem::BadRequest { .. })), "{text}: {reply:?}");
    }
    assert!(!pc.is_on());
}

#[tokio::test]
async fn a_long_message_is_cut_off_before_it_is_read() {
    let pc = Pc::new();
    let mut app = pc.connect(PROMPT);
    app.write_u32_le(MAX_REQUEST as u32 + 1).await.unwrap();
    assert!(app.read_u8().await.is_err(), "the connection is closed");
}

#[tokio::test(start_paused = true)]
async fn a_slow_message_is_given_up() {
    let pc = Pc::new();
    for start in [&b""[..], b"\x10", b"\x10\0\0\0\"sta"] {
        let mut app = pc.connect(PROMPT);
        app.write_all(start).await.unwrap();
        assert!(app.read_u8().await.is_err(), "the connection is closed");
    }
}

#[test]
fn a_ticket_is_random_and_not_logged() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let pc = Pc::new();
        let (_a, first) = waiting(&pc, &apply("test.always")).await;
        let (_b, second) = waiting(&pc, &apply("test.always")).await;
        assert_ne!(first, second);
        assert_eq!(first.to_string().len(), 32);
        assert!(!format!("{first:?}").contains(&first.to_string()));
        assert_eq!(Ticket::try_from(first.to_string()).unwrap(), first);
    });
}

fn any_json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        prop::sample::select(NAMES.to_vec()).prop_map(Value::from),
        "\\PC{0,12}".prop_map(Value::from),
    ];
    leaf.prop_recursive(3, 24, 6, |inner| {
        let key = prop::sample::select(vec![
            "apply", "undo", "look", "approve", "action", "params", "finding", "change", "anyway",
            "name", "ticket",
        ]);
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
            prop::collection::btree_map(key.prop_map(String::from), inner, 0..4)
                .prop_map(|map| json!(map)),
        ]
    })
}

/// Sends one message as an account that needs approval for everything, which
/// nobody gives.
fn throw(message: &[u8]) -> (bool, usize) {
    static RUNTIME: Mutex<Option<tokio::runtime::Runtime>> = Mutex::new(None);
    let mut runtime = RUNTIME.lock().unwrap();
    let runtime = runtime.get_or_insert_with(|| tokio::runtime::Runtime::new().unwrap());
    runtime.block_on(async {
        let pc = Pc::new();
        let mut app = pc.connect(CHILD);
        let _ = app.write_all(message).await;
        let _ = app.shutdown().await;
        let mut replies = Vec::new();
        let _ = app.read_to_end(&mut replies).await;
        (pc.is_on(), replies.len())
    })
}

proptest! {
    #[test]
    fn random_bytes_change_nothing(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        prop_assert!(!throw(&bytes).0);
    }

    #[test]
    fn random_messages_get_an_answer_and_change_nothing(message in any_json()) {
        let json = serde_json::to_vec(&message).unwrap();
        let mut bytes = (json.len() as u32).to_le_bytes().to_vec();
        bytes.extend(json);
        let (changed, replied) = throw(&bytes);
        prop_assert!(!changed);
        prop_assert!(replied > 0);
    }
}

#[tokio::test]
async fn a_slow_change_says_how_far_it_is() {
    let pc = Pc::new();
    let told = Mutex::new(Vec::new());
    let request = apply("test.slow");
    let no = async |_| Err(Problem::NotApproved);
    let reply = ask(pc.connect(APP), &request, no, &|done| told.lock().unwrap().push(done)).await;
    assert!(matches!(reply, Ok(Reply::Applied(Some(_)))), "{reply:?}");
    assert_eq!(*told.lock().unwrap(), [Some(0.25), Some(0.75)]);
}

#[tokio::test]
async fn a_change_is_finished_even_if_the_app_closes() {
    let pc = Pc::new();
    let mut app = pc.connect(APP);
    let request = serde_json::to_vec(&apply("test.slow")).unwrap();
    app.write_all(&u32::try_from(request.len()).unwrap().to_le_bytes()).await.unwrap();
    app.write_all(&request).await.unwrap();
    app.read_u8().await.unwrap(); // It has started.
    drop(app);
    assert!(!pc.is_on());
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(pc.is_on());
    let Ok(Reply::History(history)) = pc.ask(APP, Request::History).await else { panic!() };
    assert_eq!(history.len(), 1);
}

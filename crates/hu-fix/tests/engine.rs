#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hu_core::{TextRef, UndoState, UndoSupport};
use hu_fix::{About, Action, Actions, Applied, Engine, Journal, Look, Problem, Reach, Stage};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;

/// How the pretend PC misbehaves.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Fault {
    #[default]
    None,
    /// Says yes and changes nothing.
    Ignores,
    /// Changes it, then reports a failure.
    FailsAfterChanging,
    /// Changes it wrongly, and can't put it back either.
    Stuck,
    /// The program dies in the middle.
    Dies,
    CantRead,
}

#[derive(Default)]
struct Pc {
    settings: BTreeMap<String, u32>,
    fault: Fault,
    /// What was in the journal's folder at the moment of the change.
    journal_at_change: Vec<Value>,
    folder: std::path::PathBuf,
}

/// Sets one of the pretend PC's settings to 1.
struct TurnOn(Arc<Mutex<Pc>>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    name: String,
}

impl Action for TurnOn {
    const NAME: &'static str = "test.turn-on";
    const REACH: Reach = Reach::Pc;
    type Params = Which;
    type State = Option<u32>;

    fn about(&self, params: &Which) -> Result<About, Problem> {
        if params.name.is_empty() {
            return Err(Problem::bad_request("no name"));
        }
        let mut about = About::protective("test.turned-on");
        if params.name == "one-way" {
            about.undo = UndoSupport::None;
        }
        Ok(about)
    }

    fn read(&self, params: &Which) -> Result<Option<u32>, Problem> {
        let pc = self.0.lock().unwrap();
        if pc.fault == Fault::CantRead {
            return Err(Problem::failed("access denied"));
        }
        Ok(pc.settings.get(&params.name).copied())
    }

    fn is_done(&self, _: &Which, now: &Option<u32>) -> bool {
        *now == Some(1)
    }

    fn apply(&self, params: &Which, _: &Option<u32>) -> Result<(), Problem> {
        let mut pc = self.0.lock().unwrap();
        pc.journal_at_change = files(&pc.folder);
        let (value, result) = match pc.fault {
            Fault::Ignores => return Ok(()),
            Fault::Stuck => (7, Err(Problem::failed("broke"))),
            Fault::FailsAfterChanging => (1, Err(Problem::failed("broke"))),
            Fault::Dies => {
                pc.settings.insert(params.name.clone(), 1);
                drop(pc);
                panic!("power cut");
            }
            _ => (1, Ok(())),
        };
        pc.settings.insert(params.name.clone(), value);
        result
    }

    fn restore(&self, params: &Which, before: &Option<u32>) -> Result<(), Problem> {
        let mut pc = self.0.lock().unwrap();
        if pc.fault == Fault::Stuck {
            return Err(Problem::failed("still broken"));
        }
        match before {
            Some(value) => pc.settings.insert(params.name.clone(), *value),
            None => pc.settings.remove(&params.name),
        };
        Ok(())
    }
}

struct Count(Arc<Mutex<Pc>>);

impl Look for Count {
    const NAME: &'static str = "test.count";
    type Params = ();
    type Answer = usize;

    fn look(&self, (): &()) -> Result<usize, Problem> {
        Ok(self.0.lock().unwrap().settings.len())
    }
}

fn files(folder: &std::path::Path) -> Vec<Value> {
    fs::read_dir(folder)
        .unwrap()
        .map(|file| serde_json::from_slice(&fs::read(file.unwrap().path()).unwrap()).unwrap())
        .collect()
}

struct Bench {
    folder: TempDir,
    pc: Arc<Mutex<Pc>>,
    engine: Engine,
}

impl Bench {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let pc = Arc::new(Mutex::new(Pc { folder: folder.path().into(), ..Pc::default() }));
        let engine = start(&folder, &pc);
        Self { folder, pc, engine }
    }

    fn set(&self, name: &str, value: u32) {
        self.pc.lock().unwrap().settings.insert(name.into(), value);
    }

    fn get(&self, name: &str) -> Option<u32> {
        self.pc.lock().unwrap().settings.get(name).copied()
    }

    fn fault(&self, fault: Fault) {
        self.pc.lock().unwrap().fault = fault;
    }

    fn turn_on(&self, name: &str) -> Result<Applied, Problem> {
        self.engine.apply("test.turn-on", &json!({ "name": name }), "test.finding")
    }

    /// Turns it on and returns the id of the change.
    fn changed(&self, name: &str) -> String {
        match self.turn_on(name).unwrap() {
            Applied::Changed(record) => record.id,
            Applied::AlreadyDone => panic!("nothing was changed"),
        }
    }
}

fn start(folder: &TempDir, pc: &Arc<Mutex<Pc>>) -> Engine {
    let actions = Actions::new().with(TurnOn(pc.clone())).with_look(Count(pc.clone()));
    Engine::new(actions, Journal::open(folder.path()).unwrap())
}

#[test]
fn the_way_back_is_on_disk_before_anything_changes() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.changed("firewall");
    let seen = bench.pc.lock().unwrap().journal_at_change.clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["stage"], "started");
    assert_eq!(seen[0]["record"]["before"], 0);
    assert_eq!(bench.get("firewall"), Some(1));
}

#[test]
fn a_change_can_be_undone_once() {
    let bench = Bench::new();
    let id = bench.changed("firewall");
    let record = bench.engine.undo(&id, false).unwrap();
    assert!(matches!(record.undo, UndoState::Undone { .. }));
    assert_eq!(bench.get("firewall"), None, "a setting that wasn't there is removed again");
    assert_eq!(bench.engine.undo(&id, true), Err(Problem::TooLate));
}

#[test]
fn a_setting_that_is_already_right_is_left_alone() {
    let bench = Bench::new();
    bench.set("firewall", 1);
    assert_eq!(bench.turn_on("firewall"), Ok(Applied::AlreadyDone));
    assert!(bench.engine.history().unwrap().is_empty());
}

#[test]
fn nothing_changes_if_the_old_state_cant_be_read() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.fault(Fault::CantRead);
    assert!(bench.turn_on("firewall").is_err());
    assert_eq!(bench.get("firewall"), Some(0));
}

#[test]
fn nothing_changes_if_the_way_back_cant_be_written() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    let path = bench.folder.path().to_owned();
    fs::remove_dir_all(&path).unwrap();
    assert!(matches!(bench.turn_on("firewall"), Err(Problem::Failed { .. })));
    assert_eq!(bench.get("firewall"), Some(0));
    fs::create_dir(path).unwrap();
}

#[test]
fn a_change_that_windows_ignores_is_not_called_done() {
    let bench = Bench::new();
    bench.fault(Fault::Ignores);
    assert_eq!(bench.turn_on("firewall"), Err(Problem::DidNotStick));
    assert!(bench.engine.history().unwrap().is_empty());
}

#[test]
fn a_failed_change_is_put_back() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.fault(Fault::FailsAfterChanging);
    assert_eq!(bench.turn_on("firewall"), Err(Problem::failed("broke")));
    assert_eq!(bench.get("firewall"), Some(0));
    assert!(bench.engine.history().unwrap().is_empty());
}

#[test]
fn a_change_that_cant_be_put_back_stays_in_the_history() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.fault(Fault::Stuck);
    assert!(matches!(bench.turn_on("firewall"), Err(Problem::HalfDone { .. })));
    let history = bench.engine.history().unwrap();
    assert_eq!(history.len(), 1);
    bench.fault(Fault::None);
    bench.engine.undo(&history[0].id, false).unwrap();
    assert_eq!(bench.get("firewall"), Some(0));
}

#[test]
fn a_newer_choice_isnt_undone_without_asking() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    let id = bench.changed("firewall");
    bench.set("firewall", 5);
    assert_eq!(bench.engine.undo(&id, false), Err(Problem::ChangedSince));
    assert_eq!(bench.get("firewall"), Some(5));
    bench.engine.undo(&id, true).unwrap();
    assert_eq!(bench.get("firewall"), Some(0));
}

#[test]
fn an_interrupted_change_can_be_undone_after_a_restart() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.fault(Fault::Dies);
    let crash =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bench.turn_on("firewall")));
    assert!(crash.is_err());
    bench.fault(Fault::None);

    let engine = start(&bench.folder, &bench.pc);
    engine.recover().unwrap();
    let history = engine.history().unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(engine.entry(&history[0].id).unwrap().stage, Stage::Finished);
    engine.undo(&history[0].id, false).unwrap();
    assert_eq!(bench.get("firewall"), Some(0));
}

#[test]
fn an_interrupted_change_that_did_nothing_is_forgotten() {
    let bench = Bench::new();
    bench.set("firewall", 0);
    bench.fault(Fault::Dies);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bench.turn_on("firewall")));
    bench.fault(Fault::None);
    bench.set("firewall", 0);

    let engine = start(&bench.folder, &bench.pc);
    engine.recover().unwrap();
    assert!(engine.history().unwrap().is_empty());
}

#[test]
fn a_change_without_a_way_back_says_so() {
    let bench = Bench::new();
    let id = bench.changed("one-way");
    let entry = bench.engine.entry(&id).unwrap();
    assert!(matches!(entry.record.undo, UndoState::NotPossible { .. }));
    assert_eq!(bench.engine.undo(&id, true), Err(Problem::TooLate));
}

#[test]
fn a_damaged_entry_doesnt_hide_the_others() {
    let bench = Bench::new();
    bench.changed("a");
    bench.changed("b");
    fs::write(bench.folder.path().join("0123456789abcdef.json"), b"{ not json").unwrap();
    let history = bench.engine.history().unwrap();
    assert_eq!(history.len(), 2);
    assert!(history[0].id > history[1].id, "newest first");
}

#[test]
fn unknown_names_and_bad_parameters_are_refused() {
    let bench = Bench::new();
    let bad = |result: Result<Applied, Problem>| {
        assert!(matches!(result, Err(Problem::BadRequest { .. })), "{result:?}");
    };
    bad(bench.engine.apply("test.turn-off", &json!({ "name": "firewall" }), ""));
    bad(bench.engine.apply("test.turn-on", &Value::Null, ""));
    bad(bench.engine.apply("test.turn-on", &json!({ "name": "" }), ""));
    bad(bench.engine.apply("test.turn-on", &json!({ "name": "a", "value": 0 }), ""));
    assert!(bench.pc.lock().unwrap().settings.is_empty());
}

#[test]
fn an_offer_carries_the_name_and_parameters() {
    let bench = Bench::new();
    let fix = TurnOn(bench.pc.clone()).offer(&Which { name: "firewall".into() }).unwrap();
    assert_eq!(fix.id, "test.turn-on");
    assert!(fix.needs.admin, "it changes the whole PC");
    assert!(matches!(
        bench.engine.apply(&fix.id, &fix.params, "test.finding").unwrap(),
        Applied::Changed(record) if record.finding_id == "test.finding"
    ));
}

#[test]
fn a_look_answers_and_only_where_it_belongs() {
    let bench = Bench::new();
    bench.set("a", 1);
    assert_eq!(bench.engine.actions().look("test.count", &Value::Null), Ok(json!(1)));

    let pc = Arc::new(Mutex::new(Pc::default()));
    let list = || Actions::new().with(TurnOn(pc.clone())).with_look(Count(pc.clone()));
    let in_app = list().only(Reach::User);
    assert_eq!(in_app.names().count(), 0);
    assert!(in_app.look("test.count", &Value::Null).is_err());
    let in_service = list().only(Reach::Pc);
    assert_eq!(in_service.names().collect::<Vec<_>>(), ["test.turn-on"]);
}

#[test]
#[should_panic(expected = "two actions are called test.turn-on")]
fn a_name_is_only_used_once() {
    let pc = Arc::new(Mutex::new(Pc::default()));
    let _ = Actions::new().with(TurnOn(pc.clone())).and(Actions::new().with(TurnOn(pc)));
}

#[test]
fn every_problem_has_words() {
    let catalog = hu_core::Catalog::load("en").unwrap();
    for problem in [
        Problem::bad_request("x"),
        Problem::NotAllowed,
        Problem::NotApproved,
        Problem::NoService,
        Problem::Unsupported,
        Problem::Managed,
        Problem::DidNotStick,
        Problem::ChangedSince,
        Problem::TooLate,
        Problem::Busy,
        Problem::HalfDone { detail: "x".into() },
        Problem::failed("x"),
    ] {
        let id = problem.text().id;
        assert!(catalog.contains(&id), "{id}");
    }
    assert!(catalog.contains("fix.no-way-back"));
}

proptest! {
    /// An id comes from outside, and must not reach any other file.
    #[test]
    fn ids_never_leave_the_folder(id in "\\PC{0,40}") {
        let folder = TempDir::new().unwrap();
        let journal = Journal::open(folder.path()).unwrap();
        prop_assert!(journal.read(&id).unwrap().is_none());
    }
}

#[test]
fn ids_that_are_paths_find_nothing() {
    let folder = TempDir::new().unwrap();
    fs::create_dir(folder.path().join("undo")).unwrap();
    fs::write(folder.path().join("secret.json"), b"{}").unwrap();
    let journal = Journal::open(folder.path().join("undo")).unwrap();
    for id in ["../secret", "..\\secret", "C:\\secret", "/etc/passwd", "", "0123456789ABCDEF"] {
        assert_eq!(journal.read(id).unwrap(), None, "{id}");
        assert!(journal.remove(id).is_err(), "{id}");
    }
    assert!(folder.path().join("secret.json").exists());
}

/// A change that waits until it is told to go on, like a long clean-up. Its state
/// can't show afterwards whether it happened.
struct Slow {
    started: std::sync::mpsc::Sender<()>,
    go_on: Mutex<std::sync::mpsc::Receiver<()>>,
    done: AtomicBool,
}

impl Action for Slow {
    const NAME: &'static str = "test.slow";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = bool;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About { undo: UndoSupport::None, ..About::protective("test.slow-done") })
    }

    fn read(&self, (): &()) -> Result<bool, Problem> {
        Ok(self.done.load(Ordering::Acquire))
    }

    fn is_done(&self, (): &(), done: &bool) -> bool {
        *done
    }

    fn apply(&self, (): &(), _: &bool) -> Result<(), Problem> {
        self.started.send(()).unwrap();
        self.go_on.lock().unwrap().recv().map_err(|_| Problem::failed("cut off"))?;
        self.done.store(true, Ordering::Release);
        Ok(())
    }

    fn restore(&self, (): &(), _: &bool) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, (): &()) -> Option<TextRef> {
        Some("test.cut-off".into())
    }
}

/// The engine, and the ends to watch a slow change start and to let it finish.
fn slow(folder: &TempDir) -> (Engine, std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (started, seen) = std::sync::mpsc::channel();
    let (go_on, waits) = std::sync::mpsc::channel();
    let slow = Slow { started, go_on: Mutex::new(waits), done: AtomicBool::new(false) };
    let pc = Arc::new(Mutex::new(Pc { folder: folder.path().into(), ..Pc::default() }));
    let actions = Actions::new().with(slow).with(TurnOn(pc));
    (Engine::new(actions, Journal::open(folder.path()).unwrap()), seen, go_on)
}

#[test]
fn the_history_can_be_read_while_a_long_change_runs() {
    let folder = TempDir::new().unwrap();
    let (engine, started, go_on) = slow(&folder);
    let firewall = json!({ "name": "firewall" });
    let Applied::Changed(earlier) = engine.apply("test.turn-on", &firewall, "").unwrap() else {
        panic!("nothing was changed");
    };

    std::thread::scope(|scope| {
        let long = scope.spawn(|| engine.apply("test.slow", &Value::Null, ""));
        started.recv().unwrap();

        let history = engine.history().unwrap();
        assert_eq!(history.len(), 1, "what runs now isn't history yet");
        assert_eq!(history[0].id, earlier.id);
        // Others are turned away, not left waiting.
        assert_eq!(
            engine.apply("test.turn-on", &json!({ "name": "other" }), ""),
            Err(Problem::Busy)
        );
        assert_eq!(engine.undo(&earlier.id, false), Err(Problem::Busy));

        go_on.send(()).unwrap();
        assert!(matches!(long.join().unwrap(), Ok(Applied::Changed(_))));
    });

    assert_eq!(engine.history().unwrap().len(), 2);
    engine.undo(&earlier.id, false).unwrap();
}

#[test]
fn a_cut_off_change_that_cant_be_seen_stays_in_the_history() {
    let folder = TempDir::new().unwrap();
    let (engine, started, go_on) = slow(&folder);
    std::thread::scope(|scope| {
        let long = scope.spawn(|| engine.apply("test.slow", &Value::Null, ""));
        started.recv().unwrap();
        // The program dies here: what is on disk now is all the next start has.
        let on_disk = files(folder.path());
        go_on.send(()).unwrap();
        long.join().unwrap().unwrap();
        let entry = on_disk.first().unwrap();
        let name = format!("{}.json", entry["record"]["id"].as_str().unwrap());
        fs::write(folder.path().join(name), serde_json::to_vec(entry).unwrap()).unwrap();
    });

    let (next, ..) = slow(&folder);
    next.recover().unwrap();
    let history = next.history().unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].text.id, "test.cut-off");
    assert_eq!(next.entry(&history[0].id).unwrap().stage, Stage::Finished);
}

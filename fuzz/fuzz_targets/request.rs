//! Anything at all, sent to the service as if by a program on the PC.
//!
//! The first byte says who is asking, the second how: whether each message gets
//! the right length in front, and whether Windows' prompt is answered. A zero
//! byte ends a message. `$ID` stands for the id of a change that was made.
#![no_main]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hu_fix::{About, Action, Actions, Approval, Engine, Journal, Problem, Reach};
use hu_ipc::caller::{Caller, Rights};
use hu_ipc::{Reply, Request, Service, serve};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};

const CALLERS: [Caller; 4] = [
    Caller { rights: Rights::Administrator, signed_in: true },
    Caller { rights: Rights::Standard, signed_in: true },
    Caller { rights: Rights::Elevated, signed_in: true },
    Caller { rights: Rights::Administrator, signed_in: false },
];
const PROMPT: Caller = CALLERS[2];

const NAMES: [&str; 3] = ["test.always", "test.protect", "test.harmless"];
const RULES: [Approval; 3] = [Approval::Always, Approval::ToUndo, Approval::Never];

struct Switch<const N: usize>(Arc<AtomicBool>);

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

fn connect(service: &Arc<Service>, caller: Caller) -> DuplexStream {
    let (app, pipe) = duplex(1 << 20);
    let service = Arc::clone(service);
    tokio::spawn(async move {
        let _ = serve(&service, pipe, |_| Ok(caller)).await;
    });
    app
}

fn framed(message: &[u8]) -> Vec<u8> {
    let mut bytes = (message.len() as u32).to_le_bytes().to_vec();
    bytes.extend_from_slice(message);
    bytes
}

async fn reply(stream: &mut DuplexStream) -> Option<Reply> {
    let length = stream.read_u32_le().await.ok()?;
    let mut bytes = vec![0; length as usize];
    stream.read_exact(&mut bytes).await.ok()?;
    Some(serde_json::from_slice(&bytes).expect("the service only sends replies"))
}

/// Sends one message and reads everything that comes back.
async fn send(service: &Arc<Service>, caller: Caller, bytes: &[u8], approve: bool) {
    let mut app = connect(service, caller);
    if app.write_all(bytes).await.is_err() {
        return;
    }
    // Without an answer to a prompt, the app closes its side.
    if !approve {
        let _ = app.shutdown().await;
    }
    while let Some(answer) = reply(&mut app).await {
        if let Reply::NeedsApproval(ticket) = answer
            && approve
        {
            let request = serde_json::to_vec(&Request::Approve { ticket }).expect("a request");
            let mut prompt = connect(service, PROMPT);
            let _ = prompt.write_all(&framed(&request)).await;
            while reply(&mut prompt).await.is_some() {}
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let [who, how, rest @ ..] = data else { return };
    let caller = CALLERS[usize::from(who % 4)];
    let (raw, approve) = (how & 1 != 0, how & 2 != 0);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .expect("a runtime");
    let folder = tempfile::tempdir().expect("a folder");
    let on = Arc::new(AtomicBool::new(false));
    let actions = Actions::new()
        .with(Switch::<0>(on.clone()))
        .with(Switch::<1>(on.clone()))
        .with(Switch::<2>(on.clone()));
    let engine = Engine::new(actions, Journal::open(folder.path()).expect("a history"));
    // One change to ask about, undo and list.
    let made = engine.apply("test.protect", &Value::Null, "test.finding").expect("a change");
    let id = match made {
        hu_fix::Applied::Changed(record) => record.id,
        hu_fix::Applied::AlreadyDone => return,
    };
    let service = Arc::new(Service::new(engine, "1.2.3"));

    runtime.block_on(async {
        for message in rest.split(|byte| *byte == 0).take(4) {
            let message = match std::str::from_utf8(message) {
                Ok(text) => text.replace("$ID", &id).into_bytes(),
                Err(_) => message.to_vec(),
            };
            let bytes = if raw { message } else { framed(&message) };
            send(&service, caller, &bytes, approve).await;
        }
    });
});

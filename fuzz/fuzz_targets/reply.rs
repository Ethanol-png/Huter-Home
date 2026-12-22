//! Anything at all, sent back to the app where the service's answer belongs.
//!
//! The first byte says what the app asked, the second whether each message gets
//! the right length in front. A zero byte ends a message.
#![no_main]

use hu_ipc::{Request, ask};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tokio::io::{AsyncWriteExt as _, duplex};

fuzz_target!(|data: &[u8]| {
    let [what, how, rest @ ..] = data else { return };
    let request = match what % 3 {
        0 => Request::Status,
        1 => Request::History,
        _ => Request::Apply {
            action: "test.protect".into(),
            params: Value::Null,
            finding: "test.finding".into(),
        },
    };
    let mut bytes = Vec::new();
    for message in rest.split(|byte| *byte == 0) {
        if how & 1 == 0 {
            bytes.extend_from_slice(&(message.len() as u32).to_le_bytes());
        }
        bytes.extend_from_slice(message);
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (app, mut pipe) = duplex(bytes.len() + (1 << 16));
        pipe.write_all(&bytes).await.expect("room for it all");
        pipe.shutdown().await.expect("the end");
        let _ = ask(app, &request, async |_| Ok(()), &|_| ()).await;
    });
});

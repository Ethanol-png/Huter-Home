//! A stand-in worker for the tests. It crashes, hangs or lies on request.

use std::io::{self, Write as _};
use std::time::Duration;

use hu_scan::protocol::{Ask, Reply, read_ask, write_reply};

fn main() -> io::Result<()> {
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    let mut content = Vec::new();
    while let Some(ask) = read_ask(&mut input, &mut content)? {
        match (ask, content.as_slice()) {
            (Ask::Rules, _) => write_reply(&mut output, &Reply::Ready { rules: 1 })?,
            (_, b"crash") => std::process::abort(),
            (_, b"hang") => std::thread::sleep(Duration::from_secs(600)),
            (_, b"garbage") => {
                output.write_all(&[0xff; 64])?;
                output.flush()?;
            }
            _ => write_reply(&mut output, &Reply::Checked { detections: Vec::new() })?,
        }
    }
    Ok(())
}

//! Reads rules, then file contents, from stdin and answers on stdout. See
//! `hu_scan::protocol`. It ends when stdin closes.

use std::io::{self, BufReader, BufWriter};
use std::process::ExitCode;
use std::time::Duration;

use hu_scan::pool::TIMED_OUT;
use hu_scan::protocol::{Ask, Reply, read_ask, write_reply};
use hu_scan_worker::engine::{Engine, ScanFailure};
use hu_scan_worker::sandbox;

/// Shorter than the scanner's own limit, so that a slow file doesn't cost the
/// time to start a new worker.
const TIME_PER_FILE: Duration = Duration::from_secs(20);

fn main() -> ExitCode {
    // Before anything from outside is read.
    if let Err(error) = sandbox::enter() {
        eprintln!("the sandbox couldn't be set up: {error}");
        return ExitCode::FAILURE;
    }
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn serve() -> io::Result<()> {
    let mut input = BufReader::new(io::stdin().lock());
    let mut output = BufWriter::new(io::stdout().lock());
    let mut content = Vec::new();
    let mut engine = None;
    while let Some(ask) = read_ask(&mut input, &mut content)? {
        let reply = match (ask, &engine) {
            (Ask::Rules, None) => match Engine::load(&content) {
                Ok(loaded) => {
                    let rules = loaded.len();
                    engine = Some(loaded);
                    Reply::Ready { rules }
                }
                Err(error) => Reply::Failed { reason: error.to_string() },
            },
            (Ask::Scan, Some(engine)) => match engine.scan(&content, TIME_PER_FILE) {
                Ok(detections) => Reply::Checked { detections },
                Err(ScanFailure::TimedOut) => Reply::Failed { reason: TIMED_OUT.to_owned() },
                Err(ScanFailure::Other(reason)) => Reply::Failed { reason },
            },
            (Ask::Rules, Some(_)) => Reply::Failed { reason: "rules are already loaded".into() },
            (Ask::Scan, None) => Reply::Failed { reason: "no rules yet".into() },
        };
        write_reply(&mut output, &reply)?;
    }
    Ok(())
}

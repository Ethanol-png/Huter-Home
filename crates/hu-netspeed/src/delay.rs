//! How long an answer takes, on an idle line and on a busy one.
//!
//! Opening a connection takes exactly one round trip, on every system and
//! without administrator rights, so that is what gets timed.

use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{SpeedError, Stop};

const TRIES: u32 = 20;
const WAIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Delay {
    /// The usual round trip, in milliseconds.
    pub ms: f64,
    /// How much it changes from one time to the next, in milliseconds.
    pub jitter_ms: f64,
}

/// By how much the delay grows when the line is busy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Grade {
    A,
    B,
    C,
    D,
    F,
}

impl Grade {
    /// 30 ms go unnoticed. At 60, fast games suffer; at 200, calls do.
    pub fn of(added_ms: f64) -> Self {
        match added_ms {
            ms if ms < 30.0 => Self::A,
            ms if ms < 60.0 => Self::B,
            ms if ms < 200.0 => Self::C,
            ms if ms < 400.0 => Self::D,
            _ => Self::F,
        }
    }
}

fn once(address: SocketAddr) -> Option<f64> {
    let start = Instant::now();
    TcpStream::connect_timeout(&address, WAIT).ok()?;
    Some(start.elapsed().as_secs_f64() * 1000.0)
}

pub(crate) fn idle(
    address: SocketAddr,
    stop: &Stop,
    progress: &dyn Fn(f64),
) -> Result<Delay, SpeedError> {
    let mut times = Vec::new();
    for i in 0..TRIES {
        stop.check()?;
        times.extend(once(address));
        if i == 2 && times.is_empty() {
            break;
        }
        progress(f64::from(i + 1) / f64::from(TRIES));
        thread::sleep(Duration::from_millis(50));
    }
    let jitter_ms = if times.len() < 2 {
        0.0
    } else {
        times.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (times.len() - 1) as f64
    };
    let ms = median(times).ok_or_else(|| SpeedError::NoConnection("no answer".to_owned()))?;
    Ok(Delay { ms, jitter_ms })
}

/// Runs a test and times the delay next to it.
pub(crate) fn during<T>(address: SocketAddr, test: impl FnOnce() -> T) -> (T, Option<f64>) {
    let (done, is_done) = channel::<()>();
    thread::scope(|scope| {
        let watch = scope.spawn(move || {
            // The line needs a moment to fill up.
            let mut pause = Duration::from_millis(1500);
            let mut times = Vec::new();
            while is_done.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
                times.extend(once(address));
                pause = Duration::from_millis(200);
            }
            // The last one may have ended on an idle line.
            times.pop();
            median(times)
        });
        let result = test();
        drop(done);
        (result, watch.join().ok().flatten())
    })
}

/// The middle one, because a single slow answer says little.
fn median(mut times: Vec<f64>) -> Option<f64> {
    times.sort_unstable_by(f64::total_cmp);
    let middle = times.len() / 2;
    match times.len() {
        0 => None,
        n if n % 2 == 0 => Some((times[middle - 1] + times[middle]) / 2.0),
        _ => Some(times[middle]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_and_medians() {
        assert_eq!(Grade::of(-2.0), Grade::A);
        assert_eq!(Grade::of(30.0), Grade::B);
        assert_eq!(Grade::of(199.0), Grade::C);
        assert_eq!(Grade::of(1000.0), Grade::F);
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![5.0, 1.0, 100.0]), Some(5.0));
        assert_eq!(median(vec![1.0, 3.0]), Some(2.0));
    }

    #[test]
    fn a_server_that_is_not_there_is_an_error() {
        let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(matches!(
            idle(nobody, &Stop::default(), &|_| {}),
            Err(SpeedError::NoConnection(_))
        ));
    }
}

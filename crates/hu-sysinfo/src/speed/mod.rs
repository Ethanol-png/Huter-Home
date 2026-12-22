//! The PC speed test.
//!
//! Results are only compared with this PC's own earlier results. There is no
//! leaderboard, and nothing is sent anywhere.

pub mod cpu;
pub mod disk;
pub mod history;
pub mod memory;
pub mod whole;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The user pressed Stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the test was stopped")]
pub struct Stopped;

/// How long each part runs. Longer runs repeat more closely.
#[derive(Clone, Copy, Debug)]
pub struct Length {
    pub cpu: Duration,
    pub memory: Duration,
    pub disk: Duration,
    /// Size of the temporary file on each drive.
    pub disk_file: u64,
}

impl Length {
    /// About a minute, plus half a minute for each drive.
    pub const NORMAL: Self = Self {
        cpu: Duration::from_secs(20),
        memory: Duration::from_secs(3),
        disk: Duration::from_secs(5),
        disk_file: 1 << 30,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct CpuResult {
    /// Work units per second. Only means something next to another result.
    pub one_core: f64,
    pub all_cores: f64,
    /// Share of speed lost from the start to the end of the all-cores test,
    /// in percent. A big loss means the PC slows down when it gets hot.
    pub lost_when_hot: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct MemoryResult {
    /// Gigabytes read per second.
    pub read_gb_per_s: f64,
    /// Nanoseconds for one read from a random place.
    pub delay_ns: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct DiskResult {
    /// Such as `C:`.
    pub volume: String,
    /// Megabytes per second, one big file from start to end.
    pub read_mb_per_s: f64,
    pub write_mb_per_s: f64,
    /// 4 KB reads and writes per second at random places.
    pub random_reads_per_s: f64,
    pub random_writes_per_s: f64,
}

fn check(stop: &AtomicBool) -> Result<(), Stopped> {
    if stop.load(Ordering::Relaxed) { Err(Stopped) } else { Ok(()) }
}

/// The middle value, which one hiccup can't move.
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    match values.len() {
        0 => 0.0,
        count if count % 2 == 1 => values[count / 2],
        count => f64::midpoint(values[count / 2 - 1], values[count / 2]),
    }
}

/// A small, fast random sequence. Not for secrets.
struct Sequence(u64);

impl Sequence {
    fn next(&mut self) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hiccup_does_not_move_the_median() {
        assert!((median(vec![10.0, 1000.0, 11.0, 9.0, 10.5]) - 10.5).abs() < 1e-9);
        assert!((median(vec![1.0, 3.0]) - 2.0).abs() < 1e-9);
        assert!(median(vec![]).abs() < 1e-9);
    }
}

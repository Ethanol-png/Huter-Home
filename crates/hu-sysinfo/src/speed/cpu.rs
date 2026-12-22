//! Processor speed on one core and on all of them.

use std::hint::black_box;
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::{CpuResult, Sequence, Stopped, check, median};

/// Speed is noted this often. The median of these is the result.
const WINDOW: Duration = Duration::from_millis(250);

/// Runs both tests for `length` each.
pub fn measure(length: Duration, stop: &AtomicBool) -> Result<CpuResult, Stopped> {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let one = run(1, length, stop)?;
    let all = run(cores, length, stop)?;
    Ok(CpuResult {
        lost_when_hot: lost_when_hot(&all),
        one_core: median(one),
        all_cores: median(all),
    })
}

/// Work units per second, one value per window.
fn run(threads: usize, length: Duration, stop: &AtomicBool) -> Result<Vec<f64>, Stopped> {
    let done = AtomicU64::new(0);
    let finished = AtomicBool::new(false);
    thread::scope(|scope| {
        for seed in 0..threads as u64 {
            let (done, finished) = (&done, &finished);
            scope.spawn(move || {
                let mut work = Work::new(seed);
                while !finished.load(Ordering::Relaxed) {
                    work.unit();
                    done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        let result = watch(length, &done, stop);
        // Also when stopped: the scope waits for the threads.
        finished.store(true, Ordering::Relaxed);
        result
    })
}

fn watch(length: Duration, done: &AtomicU64, stop: &AtomicBool) -> Result<Vec<f64>, Stopped> {
    // Processors take a moment to speed up, so the first window doesn't count.
    thread::sleep(WINDOW);
    let start = Instant::now();
    let mut windows = Vec::new();
    let (mut last_time, mut last_done) = (start, done.load(Ordering::Relaxed));
    while start.elapsed() < length {
        check(stop)?;
        thread::sleep(WINDOW);
        let (time, count) = (Instant::now(), done.load(Ordering::Relaxed));
        windows.push((count - last_done) as f64 / (time - last_time).as_secs_f64());
        (last_time, last_done) = (time, count);
    }
    Ok(windows)
}

/// Compares the last fifth of a run with the first.
fn lost_when_hot(windows: &[f64]) -> f64 {
    let part = (windows.len() / 5).max(1);
    if windows.len() < 2 * part {
        return 0.0;
    }
    let first = median(windows[..part].to_vec());
    let last = median(windows[windows.len() - part..].to_vec());
    if first > 0.0 { ((first - last) / first * 100.0).max(0.0) } else { 0.0 }
}

/// A mix of what everyday programs do: whole numbers, decimals, sorting.
struct Work {
    numbers: Vec<u64>,
    decimals: Vec<f64>,
    sequence: Sequence,
}

impl Work {
    fn new(seed: u64) -> Self {
        let mut sequence = Sequence(seed);
        Self {
            // Small enough to stay in the core's own cache, so that this
            // measures the processor and not the memory.
            numbers: (0..512).map(|_| sequence.next()).collect(),
            decimals: (0..512).map(|index| 1.0 + f64::from(index) / 512.0).collect(),
            sequence,
        }
    }

    fn unit(&mut self) {
        for number in &mut self.numbers {
            *number = (number.rotate_left(13) ^ self.sequence.next()).wrapping_mul(0x5851_f42d);
        }
        self.numbers.sort_unstable();
        for (decimal, number) in self.decimals.iter_mut().zip(&self.numbers) {
            let next = (*decimal * 1.000_1 + (*number & 0xff) as f64).sqrt();
            *decimal = next.sin().abs() + 1.0;
        }
        black_box((&self.numbers, &self.decimals));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_run_gives_a_result() {
        let result = measure(Duration::from_millis(500), &AtomicBool::new(false)).unwrap();
        assert!(result.one_core > 0.0);
        assert!(result.all_cores > 0.0);
        assert!((0.0..=100.0).contains(&result.lost_when_hot));
    }

    #[test]
    fn stopping_ends_it_soon() {
        let start = Instant::now();
        let stopped = measure(Duration::from_secs(60), &AtomicBool::new(true));
        assert_eq!(stopped, Err(Stopped));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn slowing_down_is_measured_against_the_start() {
        let windows = [100.0, 101.0, 99.0, 90.0, 80.0, 75.0, 71.0, 70.0, 70.0, 70.0];
        assert!((lost_when_hot(&windows) - 30.35).abs() < 0.1);
        assert!(lost_when_hot(&[100.0; 10]).abs() < 1e-9);
        // Getting faster isn't a loss.
        assert!(lost_when_hot(&[50.0, 60.0, 70.0, 80.0, 90.0]).abs() < 1e-9);
        assert!(lost_when_hot(&[1.0]).abs() < 1e-9);
    }
}

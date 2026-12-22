//! Memory speed: how much per second, and how long one read takes.

use std::hint::black_box;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::{MemoryResult, Sequence, Stopped, check, median};

/// Bigger than the processor's caches, or the test would measure those.
const BYTES: usize = 256 << 20;

/// Runs both tests for `length` each.
pub fn measure(length: Duration, stop: &AtomicBool) -> Result<MemoryResult, Stopped> {
    let read_gb_per_s = read_speed(BYTES, length, stop)?;
    let delay_ns = delay(BYTES, length, stop)?;
    Ok(MemoryResult { read_gb_per_s, delay_ns })
}

fn read_speed(bytes: usize, length: Duration, stop: &AtomicBool) -> Result<f64, Stopped> {
    let numbers: Vec<u64> = (0..bytes as u64 / 8).collect();
    let start = Instant::now();
    let mut speeds = Vec::new();
    while speeds.is_empty() || start.elapsed() < length {
        check(stop)?;
        let round = Instant::now();
        // Four sums at a time, so that adding isn't what takes the time.
        let sums = numbers.chunks_exact(4).fold([0u64; 4], |mut sums, four| {
            for (sum, number) in sums.iter_mut().zip(four) {
                *sum = sum.wrapping_add(*number);
            }
            sums
        });
        black_box(sums);
        speeds.push(bytes as f64 / 1e9 / round.elapsed().as_secs_f64());
    }
    Ok(median(speeds))
}

/// Follows a chain that visits every place once in random order. Each step
/// needs the one before it, so the processor can't read ahead.
fn delay(bytes: usize, length: Duration, stop: &AtomicBool) -> Result<f64, Stopped> {
    const STEPS: u32 = 1 << 18;
    let chain = one_big_circle(bytes / 4);
    let start = Instant::now();
    let mut delays = Vec::new();
    let mut place = 0;
    while delays.is_empty() || start.elapsed() < length {
        check(stop)?;
        let round = Instant::now();
        for _ in 0..STEPS {
            place = chain[place as usize];
        }
        black_box(place);
        delays.push(round.elapsed().as_secs_f64() * 1e9 / f64::from(STEPS));
    }
    Ok(median(delays))
}

/// Sattolo's shuffle: a random order that is one single circle, so the walk
/// can't get stuck in a small one that fits into the cache.
fn one_big_circle(count: usize) -> Vec<u32> {
    let mut order: Vec<u32> = (0..count as u32).collect();
    let mut sequence = Sequence(7);
    for index in (1..count).rev() {
        order.swap(index, sequence.below(index as u64) as usize);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circle_visits_every_place() {
        let circle = one_big_circle(1000);
        let mut place = 0;
        for step in 1..=1000 {
            place = circle[place as usize];
            assert_eq!(place == 0, step == 1000, "back at the start after {step} steps");
        }
    }

    #[test]
    fn a_small_run_gives_a_result() {
        let stop = AtomicBool::new(false);
        assert!(read_speed(1 << 20, Duration::ZERO, &stop).unwrap() > 0.0);
        assert!(delay(1 << 20, Duration::ZERO, &stop).unwrap() > 0.0);
        assert_eq!(delay(1 << 20, Duration::ZERO, &AtomicBool::new(true)), Err(Stopped));
    }
}

//! How long a step will take, from how long it took on this PC before.

use std::io;
use std::path::PathBuf;

use hu_sysinfo::list_file::ListFile;
use serde::{Deserialize, Serialize};

use crate::StepId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Find,
    Apply,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub step: StepId,
    pub phase: Phase,
    /// What the step counted, such as files. 0 if it counts nothing.
    pub units: u64,
    pub seconds: f64,
}

const KEEP: usize = 400;
const LOOK_AT: usize = 5;

#[derive(Clone, Debug)]
pub struct History(ListFile<Timing>);

impl History {
    pub fn new(file: PathBuf) -> Self {
        Self(ListFile::new(file, KEEP))
    }

    pub fn add(&self, timing: Timing) -> io::Result<()> {
        self.0.add(timing)
    }

    /// Without a readable history everything gets the first-run guess.
    pub fn read(&self) -> Vec<Timing> {
        self.0.read().unwrap_or_default()
    }
}

/// Guesses used before this PC has its own numbers. Rather too long than short.
fn first_guess(step: StepId, phase: Phase, units: Option<u64>) -> f64 {
    let per_unit = match (step, phase) {
        (StepId::Junk | StepId::BrowserData, Phase::Apply) => 0.004,
        (StepId::Fixes, Phase::Apply) => 3.0,
        (StepId::RestorePoint, Phase::Apply) => 60.0,
        (StepId::Windows, Phase::Apply) => 600.0,
        (StepId::WindowsFiles, Phase::Apply) => 900.0,
        (StepId::Threats, Phase::Apply) => 2.0,
        (StepId::Leftovers, Phase::Apply) => 0.01,
        (StepId::Drives, Phase::Apply) => 300.0,
        // A download and an install.
        (StepId::Updates, Phase::Apply) => 90.0,
        (StepId::WindowsUpdates, Phase::Apply) => 300.0,
        (StepId::Drivers, Phase::Apply) => 120.0,
        _ => 0.0,
    };
    let fixed = match (step, phase) {
        (StepId::Junk | StepId::BrowserData, Phase::Find) => 30.0,
        (StepId::Health, _) | (StepId::Fixes, Phase::Find) => 20.0,
        // A quick malware scan reads a lot of files.
        (StepId::Threats, Phase::Find) => 180.0,
        (StepId::Leftovers, Phase::Find) => 40.0,
        // Asking Windows Update takes a while.
        (StepId::WindowsUpdates, Phase::Find) => 90.0,
        _ => 3.0,
    };
    fixed + per_unit * units.unwrap_or_default() as f64
}

/// The seconds a step should take, from the last runs like it. `units` is what
/// is known up front.
pub(crate) fn seconds(past: &[Timing], step: StepId, phase: Phase, units: Option<u64>) -> f64 {
    let like: Vec<&Timing> =
        past.iter().rev().filter(|t| t.step == step && t.phase == phase).take(LOOK_AT).collect();
    if like.is_empty() {
        return first_guess(step, phase, units);
    }
    if let Some(units) = units.filter(|units| *units > 0) {
        let each: Vec<f64> =
            like.iter().filter(|t| t.units > 0).map(|t| t.seconds / t.units as f64).collect();
        if !each.is_empty() {
            return median(each) * units as f64;
        }
    }
    median(like.iter().map(|t| t.seconds).collect())
}

/// What is left of a running step. Once enough is done, its own speed tells
/// more than earlier runs.
pub(crate) fn left(expected: f64, elapsed: f64, done: u64, total: Option<u64>) -> f64 {
    match total.filter(|total| *total > 0) {
        Some(total) => {
            let part = (done.min(total)) as f64 / total as f64;
            if part > 0.2 && elapsed > 1.0 {
                elapsed * (1.0 - part) / part
            } else {
                expected * (1.0 - part)
            }
        }
        // It already took as long as expected, so a little longer.
        None => (expected - elapsed).max(expected * 0.1),
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() % 2 {
        0 => (values[middle - 1] + values[middle]) / 2.0,
        _ => values[middle],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn past(seconds: &[(u64, f64)]) -> Vec<Timing> {
        seconds
            .iter()
            .map(|&(units, seconds)| Timing {
                step: StepId::Junk,
                phase: Phase::Apply,
                units,
                seconds,
            })
            .collect()
    }

    #[test]
    fn a_known_amount_uses_the_speed_of_the_last_five_runs() {
        let past = past(&[(1, 900.0), (100, 10.0), (200, 20.0), (50, 5.0), (10, 1.0), (10, 30.0)]);
        // The oldest run is left out, and one slow run doesn't move the middle.
        let guess = seconds(&past, StepId::Junk, Phase::Apply, Some(1000));
        assert!((guess - 100.0).abs() < 1e-9, "{guess}");
    }

    #[test]
    fn without_an_amount_the_usual_duration_counts() {
        let past = past(&[(0, 4.0), (0, 8.0), (0, 6.0)]);
        assert_eq!(seconds(&past, StepId::Junk, Phase::Apply, None), 6.0);
        assert_eq!(seconds(&[], StepId::Health, Phase::Find, None), 20.0);
    }

    #[test]
    fn a_running_step_learns_from_itself() {
        assert_eq!(left(100.0, 2.0, 1, Some(10)), 90.0);
        assert_eq!(left(100.0, 30.0, 5, Some(10)), 30.0);
        assert_eq!(left(10.0, 100.0, 3, None), 1.0);
        assert_eq!(left(10.0, 4.0, 3, None), 6.0);
        assert_eq!(left(10.0, 1.0, 99, Some(10)), 0.0);
    }
}

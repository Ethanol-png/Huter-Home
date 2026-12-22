//! Progress, stopping and skipped files, shared by every long-running job.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use crate::guard::SkipReason;

/// How far a job has come. `total_*` is `None` while the size isn't known yet,
/// so the screen can show a moving bar instead of an invented percentage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Progress {
    pub files: u64,
    pub bytes: u64,
    pub total_files: Option<u64>,
    pub total_bytes: Option<u64>,
}

/// Lets the caller follow a job and stop it.
pub struct Control<'a> {
    stop: &'a AtomicBool,
    on_progress: &'a (dyn Fn(Progress) + Sync),
    gate: &'a (dyn Fn() + Sync),
}

impl<'a> Control<'a> {
    pub fn new(stop: &'a AtomicBool, on_progress: &'a (dyn Fn(Progress) + Sync)) -> Self {
        Self { stop, on_progress, gate: &|| {} }
    }

    /// Runs `gate` before the job looks whether to stop, which every job does
    /// between files. A gate that waits pauses the job.
    #[must_use]
    pub fn gated(mut self, gate: &'a (dyn Fn() + Sync)) -> Self {
        self.gate = gate;
        self
    }

    pub fn stopped(&self) -> bool {
        (self.gate)();
        self.stop.load(Ordering::Relaxed)
    }

    pub(crate) fn report(&self, progress: Progress) {
        (self.on_progress)(progress);
    }
}

impl Control<'static> {
    /// For callers that don't need progress or a stop button.
    pub fn unattended() -> Self {
        static NEVER: AtomicBool = AtomicBool::new(false);
        Self { stop: &NEVER, on_progress: &|_| {}, gate: &|| {} }
    }
}

/// A file that was left alone, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Skipped {
    #[serde(serialize_with = "crate::path_serde::display")]
    pub path: PathBuf,
    pub reason: SkipReason,
}

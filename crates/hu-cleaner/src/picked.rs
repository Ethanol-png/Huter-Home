//! Removing files the user picked themselves: large files and duplicates.
//!
//! These are the user's own files, so there's no allow-list to lean on.
//! Instead the user names each file, system and app folders are refused, and
//! every file goes to the holding area.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::guard::{Guard, SkipReason};
use crate::holding::{HoldingArea, Moved, Reason, Unit};
use crate::large::LargeFile;
use crate::run::Control;

/// Moves large files the user ticked. A file that changed since the list was
/// made is skipped.
pub fn hold_large_files(
    chosen: &[LargeFile],
    guard: &Guard,
    holding: &HoldingArea,
    control: &Control<'_>,
    now: SystemTime,
) -> io::Result<Moved> {
    let units = units(chosen.iter().map(|file| file.path.clone()), "large-file");
    let recheck = |unit: usize, path: &Path| {
        let checked = guard.check_picked(path)?;
        if checked.fingerprint() != chosen[unit].fingerprint {
            return Err(SkipReason::Changed);
        }
        Ok(checked)
    };
    holding.hold(Reason::LargeFiles, &units, &recheck, control, now)
}

pub(crate) fn units(files: impl Iterator<Item = PathBuf>, rule: &str) -> Vec<Unit> {
    files.map(|path| Unit { rule: rule.to_owned(), files: vec![path] }).collect()
}

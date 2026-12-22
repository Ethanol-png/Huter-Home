//! What is in a folder, without touching it.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::run::Control;
use crate::walk;

/// Program files kept for a closer look.
const SAMPLES: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Survey {
    pub bytes: u64,
    /// `.exe` and `.dll` files.
    pub programs: u64,
    pub libraries: u64,
    /// The first of those files, at most 500.
    pub samples: Vec<PathBuf>,
    /// When a file in it was last made or written. Never when it was read.
    pub newest: SystemTime,
}

/// Looks through a folder that has been left alone since `since`. `None` if a
/// file in it is newer than that, if any of it can't be read, if it holds more
/// than `most` files, or if the look was stopped. It gives up at the first of
/// these, as far as it can.
pub fn survey(
    folder: &Path,
    most: u64,
    since: SystemTime,
    control: &Control<'_>,
) -> Option<Survey> {
    let mut found = Survey {
        bytes: 0,
        programs: 0,
        libraries: 0,
        samples: Vec::new(),
        newest: SystemTime::UNIX_EPOCH,
    };
    let mut files = 0;
    let settled = Cell::new(false);
    let unreadable = walk::files(folder, control, &|_| !settled.get(), &mut |path, metadata| {
        files += 1;
        let written = metadata.modified().ok();
        let newest = written.map(|written| written.max(metadata.created().unwrap_or(written)));
        match newest {
            Some(newest) if newest <= since && files <= most => {
                found.newest = found.newest.max(newest);
            }
            _ => settled.set(true),
        }
        found.bytes += metadata.len();
        let kind = path.extension().and_then(|extension| extension.to_str());
        let library = match kind.map(str::to_ascii_lowercase).as_deref() {
            Some("dll") => true,
            Some("exe") => false,
            _ => return,
        };
        found.libraries += u64::from(library);
        found.programs += 1;
        if found.samples.len() < SAMPLES {
            found.samples.push(path);
        }
    });
    (unreadable == 0 && !settled.get() && !control.stopped()).then_some(found)
}

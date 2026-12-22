//! What is in a folder, without touching it.

use std::path::Path;
use std::time::SystemTime;

use crate::run::Control;
use crate::walk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Survey {
    pub bytes: u64,
    /// `.exe` and `.dll` files.
    pub programs: u64,
    pub libraries: u64,
    /// When a file in it was last made or written. Never when it was read.
    pub newest: SystemTime,
}

/// Looks through a folder. `None` if any of it can't be read, if it holds more
/// than `most` files, or if the look was stopped: what wasn't seen could change
/// the answer.
pub fn survey(folder: &Path, most: u64, control: &Control<'_>) -> Option<Survey> {
    let mut found = Survey { bytes: 0, programs: 0, libraries: 0, newest: SystemTime::UNIX_EPOCH };
    let mut files = 0;
    let mut unsure = false;
    let unreadable = walk::files(folder, control, &|_| true, &mut |path, metadata| {
        files += 1;
        if files > most {
            unsure = true;
            return;
        }
        found.bytes += metadata.len();
        let kind = path.extension().and_then(|extension| extension.to_str());
        match kind.map(str::to_ascii_lowercase).as_deref() {
            Some("dll") => {
                found.libraries += 1;
                found.programs += 1;
            }
            Some("exe") => found.programs += 1,
            _ => {}
        }
        match metadata.modified() {
            Ok(written) => {
                let made = metadata.created().unwrap_or(written);
                found.newest = found.newest.max(written).max(made);
            }
            Err(_) => unsure = true,
        }
    });
    (unreadable == 0 && !unsure && !control.stopped()).then_some(found)
}

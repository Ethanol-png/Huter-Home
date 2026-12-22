//! Walks a folder without ever following a link.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

use crate::os;
use crate::run::Control;

/// Calls `visit` for every regular file below `folder`.
///
/// `enter` decides whether to look inside a folder. Links, junctions and mount
/// points are never entered. Returns how many folders couldn't be read, so the
/// screen can say that the result is incomplete.
pub(crate) fn files(
    folder: &Path,
    control: &Control<'_>,
    enter: &dyn Fn(&Path) -> bool,
    visit: &mut dyn FnMut(PathBuf, &Metadata),
) -> u64 {
    let mut unreadable = 0;
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            unreadable += 1;
            continue;
        };
        for entry in entries.flatten() {
            if control.stopped() {
                return unreadable;
            }
            // This doesn't follow links, and on Windows costs no extra read.
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if os::is_link(&metadata) {
                continue;
            }
            let path = entry.path();
            if metadata.is_dir() {
                if enter(&path) {
                    waiting.push(path);
                }
            } else if metadata.is_file() {
                visit(path, &metadata);
            }
        }
    }
    unreadable
}

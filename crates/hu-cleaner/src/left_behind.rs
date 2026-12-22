//! What an uninstalled app left behind: folders in the user's app data, and
//! shortcuts that lead nowhere.
//!
//! This module only moves what it is told to, after its own checks. Which
//! folders belonged to an app is worked out in `hu-apps`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::guard::{CheckedFolder, Fingerprint, Guard, SkipReason};
use crate::holding::{HoldingArea, Moved, Reason, Unit};
use crate::run::Control;
use crate::walk;

/// A folder as it was when the user saw it.
#[derive(Clone, Debug)]
pub struct LeftFolder {
    folder: CheckedFolder,
    files: Vec<(PathBuf, Fingerprint)>,
    pub bytes: u64,
    pub unreadable_folders: u64,
}

impl LeftFolder {
    /// Looks at a folder. Changes nothing.
    ///
    /// A folder with a password store or bookmarks in it is refused as a whole:
    /// taking everything else would leave a broken remainder.
    pub fn look(folder: &Path, guard: &Guard, control: &Control<'_>) -> Result<Self, SkipReason> {
        let folder = guard.check_left_behind(folder)?;
        let mut files = Vec::new();
        let mut bytes = 0;
        let mut refused = None;
        let unreadable_folders =
            walk::files(folder.path(), control, &|_| true, &mut |path, metadata| {
                match guard.check_file_left_behind(&folder, &path) {
                    Ok(file) => {
                        bytes += metadata.len();
                        files.push((path, file.fingerprint()));
                    }
                    Err(SkipReason::Protected) => refused = Some(SkipReason::Protected),
                    // Left out here, so it also stays when the rest goes.
                    Err(_) => {}
                }
            });
        match refused {
            Some(reason) => Err(reason),
            None => Ok(Self { folder, files, bytes, unreadable_folders }),
        }
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn files(&self) -> u64 {
        self.files.len() as u64
    }
}

/// A shortcut in the Start menu or on the desktop.
#[derive(Clone, Debug)]
pub struct LeftShortcut {
    path: PathBuf,
    fingerprint: Fingerprint,
}

impl LeftShortcut {
    pub fn look(path: &Path) -> Result<Self, SkipReason> {
        let fingerprint = shortcut(path)?;
        Ok(Self { path: path.to_owned(), fingerprint })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn shortcut(path: &Path) -> Result<Fingerprint, SkipReason> {
    let is_shortcut = path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("lnk") || extension.eq_ignore_ascii_case("url")
    });
    if !is_shortcut {
        return Err(SkipReason::NotAllowed);
    }
    Ok(crate::guard::checked_file(path.to_owned())?.fingerprint())
}

/// Moves folders and shortcuts to the holding area. A file that changed since
/// the user saw it stays, and so do the folders around it.
pub fn hold(
    folders: &[&LeftFolder],
    shortcuts: &[&LeftShortcut],
    guard: &Guard,
    holding: &HoldingArea,
    control: &Control<'_>,
    now: SystemTime,
) -> io::Result<Moved> {
    let unit = |rule: &str, path: &Path| Unit { rule: rule.to_owned(), files: vec![path.into()] };
    let mut units = Vec::new();
    let mut expected = Vec::new();
    for left in folders {
        for (path, fingerprint) in &left.files {
            units.push(unit("left-folder", path));
            expected.push((Some(&left.folder), *fingerprint));
        }
    }
    for left in shortcuts {
        units.push(unit("left-shortcut", &left.path));
        expected.push((None, left.fingerprint));
    }
    let recheck = |unit: usize, path: &Path| {
        let (folder, fingerprint) = expected[unit];
        let checked = match folder {
            Some(folder) => {
                guard.check_left_behind(folder.path())?;
                guard.check_file_left_behind(folder, path)?
            }
            None => {
                shortcut(path)?;
                crate::guard::checked_file(fs::canonicalize(path)?)?
            }
        };
        if checked.fingerprint() != fingerprint {
            return Err(SkipReason::Changed);
        }
        Ok(checked)
    };
    let moved = holding.hold(Reason::Leftovers, &units, &recheck, control, now)?;
    for left in folders {
        remove_empty(left.path());
    }
    Ok(moved)
}

/// Removes folders that hold nothing any more. Windows refuses to remove one
/// that isn't empty, so nothing can be lost here.
fn remove_empty(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_real_folder = entry
            .metadata()
            .is_ok_and(|metadata| metadata.is_dir() && !crate::os::is_link(&metadata));
        if is_real_folder {
            remove_empty(&entry.path());
        }
    }
    let _ = fs::remove_dir(folder);
}

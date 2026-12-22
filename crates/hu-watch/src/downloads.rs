//! New files in the Downloads folder, once they are complete.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What browsers call a file until it is complete.
const UNFINISHED: [&str; 5] = ["crdownload", "part", "partial", "download", "tmp"];

/// Files that are new and haven't changed between two looks are handed out
/// once.
#[derive(Debug)]
pub struct Downloads {
    folder: PathBuf,
    known: HashMap<PathBuf, Seen>,
    /// What changed before this was there already.
    since: SystemTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    bytes: u64,
    changed: SystemTime,
    handed_out: bool,
}

impl Downloads {
    pub fn new(folder: PathBuf, since: SystemTime) -> Self {
        Self { folder, known: HashMap::new(), since }
    }

    /// The files that are new and complete. Folders inside aren't looked into.
    pub fn look(&mut self) -> io::Result<Vec<PathBuf>> {
        let mut now = HashMap::new();
        let mut new = Vec::new();
        for entry in fs::read_dir(&self.folder)?.flatten() {
            // Not followed: a link says nothing about a download.
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(changed) = meta.modified() else { continue };
            // Moving a file into the folder keeps its old date of change.
            let arrived = meta.created().map_or(changed, |created| created.max(changed));
            let path = entry.path();
            if !meta.is_file() || is_unfinished(&path) {
                continue;
            }
            let mut seen = Seen { bytes: meta.len(), changed, handed_out: arrived <= self.since };
            if let Some(last) = self.known.get(&path) {
                let same = (last.bytes, last.changed) == (seen.bytes, seen.changed);
                seen.handed_out |= last.handed_out && same;
                if same && !seen.handed_out {
                    seen.handed_out = true;
                    new.push(path.clone());
                }
            }
            now.insert(path, seen);
        }
        self.known = now;
        Ok(new)
    }
}

fn is_unfinished(path: &Path) -> bool {
    path.extension().is_some_and(|ext| UNFINISHED.iter().any(|u| ext.eq_ignore_ascii_case(u)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_download_is_handed_out_once_it_is_complete() {
        let temp = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = temp.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        file("old.txt", "old");
        let since = SystemTime::now() + Duration::from_secs(1);
        let mut downloads = Downloads::new(temp.path().to_owned(), since);
        assert!(downloads.look().unwrap().is_empty());
        assert!(downloads.look().unwrap().is_empty(), "old files are no news");

        let mut downloads = Downloads::new(temp.path().to_owned(), SystemTime::UNIX_EPOCH);
        fs::remove_file(temp.path().join("old.txt")).unwrap();
        file("app.exe.crdownload", "half");
        let app = file("app.exe", "half");
        assert!(downloads.look().unwrap().is_empty(), "it may still grow");
        file("app.exe", "complete");
        assert!(downloads.look().unwrap().is_empty(), "it grew");
        assert_eq!(downloads.look().unwrap(), std::slice::from_ref(&app));
        assert!(downloads.look().unwrap().is_empty());
        file("app.exe", "another version");
        downloads.look().unwrap();
        assert_eq!(downloads.look().unwrap(), [app]);
    }
}

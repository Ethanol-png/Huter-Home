//! Lists the files below some folders.

use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use crate::report::{NotChecked, Why};

/// Walks folders without following links, so that a link can't lead the scan
/// in circles or out of the chosen folder.
#[derive(Debug, Default)]
pub struct Walk {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
    skip: Vec<PathBuf>,
    seen: HashSet<PathBuf>,
}

#[derive(Debug)]
pub enum Step {
    File(PathBuf),
    Skipped(NotChecked),
}

impl Walk {
    /// `skip` names folders to leave out, such as the quarantine itself.
    pub fn new(roots: &[PathBuf], skip: &[PathBuf]) -> Self {
        let mut walk = Self {
            skip: skip.iter().filter_map(|p| fs::canonicalize(p).ok()).collect(),
            ..Self::default()
        };
        // Last in, first out: this keeps the order of `roots`.
        for root in roots.iter().rev() {
            // Also gives the `\\?\` form that copes with long paths.
            let Ok(root) = fs::canonicalize(root) else { continue };
            match fs::metadata(&root) {
                Ok(m) if m.is_dir() => walk.folders.push(root),
                Ok(m) if m.is_file() && walk.seen.insert(root.clone()) => {
                    walk.files.push(root);
                }
                _ => {}
            }
        }
        walk
    }

    fn open(&mut self, folder: &Path) -> io::Result<Vec<Step>> {
        let mut skipped = Vec::new();
        for entry in fs::read_dir(folder)? {
            let Ok(entry) = entry else { continue };
            // This doesn't follow links.
            let Ok(metadata) = entry.metadata() else { continue };
            let path = entry.path();
            if metadata.is_dir() {
                self.folders.push(path);
            } else if metadata.is_file() {
                if is_cloud_only(&metadata) {
                    skipped.push(Step::Skipped(NotChecked { path, why: Why::CloudOnly }));
                } else if !self.seen.contains(&path) {
                    self.files.push(path);
                }
            }
        }
        Ok(skipped)
    }
}

impl Iterator for Walk {
    type Item = Vec<Step>;

    /// One folder's files at a time.
    fn next(&mut self) -> Option<Vec<Step>> {
        loop {
            if !self.files.is_empty() {
                let files = std::mem::take(&mut self.files);
                return Some(files.into_iter().map(Step::File).collect());
            }
            let folder = self.folders.pop()?;
            if self.skip.contains(&folder) || !self.seen.insert(folder.clone()) {
                continue;
            }
            match self.open(&folder) {
                Ok(skipped) if !skipped.is_empty() => return Some(skipped),
                Ok(_) => {}
                Err(error) => {
                    let why = why_not(&error);
                    return Some(vec![Step::Skipped(NotChecked { path: folder, why })]);
                }
            }
        }
    }
}

pub(crate) fn why_not(error: &io::Error) -> Why {
    // Windows' "sharing violation" and "lock violation".
    if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)) {
        return Why::InUse;
    }
    match error.kind() {
        io::ErrorKind::PermissionDenied => Why::NoAccess,
        _ => Why::ReadError,
    }
}

/// Opening such a file would download it.
#[cfg(windows)]
pub(crate) fn is_cloud_only(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    metadata.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(not(windows))]
pub(crate) fn is_cloud_only(_: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(walk: Walk) -> Vec<PathBuf> {
        let mut files: Vec<_> = walk
            .flatten()
            .filter_map(|step| match step {
                Step::File(path) => Some(path),
                Step::Skipped(_) => None,
            })
            .collect();
        files.sort();
        files
    }

    #[test]
    fn lists_each_file_once_and_leaves_out_skipped_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        for folder in ["a/b", "quarantine"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in ["1", "a/2", "a/b/3", "quarantine/4"] {
            fs::write(root.join(file), file).unwrap();
        }
        let roots = [root.join("a/2"), root.clone(), root.join("a"), root.join("missing")];
        let walk = Walk::new(&roots, &[root.join("quarantine")]);
        assert_eq!(files(walk), [root.join("1"), root.join("a/2"), root.join("a/b/3")]);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir(root.join("in")).unwrap();
        fs::write(root.join("outside"), "x").unwrap();
        std::os::unix::fs::symlink(&root, root.join("in/loop")).unwrap();
        std::os::unix::fs::symlink(root.join("outside"), root.join("in/link")).unwrap();
        assert!(files(Walk::new(&[root.join("in")], &[])).is_empty());
    }
}

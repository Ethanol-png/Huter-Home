//! Disk usage map: which folders take the space. Reads only.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::os;
use crate::run::{Control, Progress};

/// A folder in the map. Sizes are space on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "MapFolder"))]
pub struct Folder {
    pub name: String,
    pub bytes: u64,
    pub files: u64,
    /// Biggest first. Small folders are left out; `bytes` still counts them.
    pub folders: Vec<Folder>,
    pub unreadable_folders: u64,
}

/// How much detail to keep.
#[derive(Clone, Copy, Debug)]
pub struct Detail {
    /// Levels below the start.
    pub depth: usize,
    /// Folders kept on each level.
    pub folders: usize,
}

impl Default for Detail {
    fn default() -> Self {
        Self { depth: 4, folders: 12 }
    }
}

/// Measures `folder`. Links aren't followed, so nothing is counted twice.
pub fn measure(folder: &Path, detail: Detail, control: &Control<'_>) -> Folder {
    let mut progress = Progress::default();
    let mut total = measure_folder(folder, detail, detail.depth, control, &mut progress);
    total.name = crate::path_serde::readable(folder);
    total
}

fn measure_folder(
    folder: &Path,
    detail: Detail,
    levels: usize,
    control: &Control<'_>,
    progress: &mut Progress,
) -> Folder {
    let mut total = Folder {
        name: folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        ..Folder::default()
    };
    let Ok(entries) = fs::read_dir(folder) else {
        total.unreadable_folders = 1;
        return total;
    };
    for entry in entries.flatten() {
        if control.stopped() {
            break;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if os::is_link(&metadata) {
            continue;
        }
        if metadata.is_dir() {
            let below =
                measure_folder(&entry.path(), detail, levels.saturating_sub(1), control, progress);
            total.bytes += below.bytes;
            total.files += below.files;
            total.unreadable_folders += below.unreadable_folders;
            if levels > 0 {
                total.folders.push(below);
            }
        } else {
            let bytes = os::size_on_disk(&entry.path(), &metadata);
            total.bytes += bytes;
            total.files += 1;
            progress.files += 1;
            progress.bytes += bytes;
            control.report(*progress);
        }
    }
    total.folders.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    total.folders.truncate(detail.folders);
    total
}

/// Drops folders that lie inside another one, so no file is seen twice.
pub(crate) fn without_nested(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut resolved: Vec<PathBuf> =
        folders.iter().filter_map(|folder| fs::canonicalize(folder).ok()).collect();
    resolved.sort();
    resolved.dedup();
    let mut kept: Vec<PathBuf> = Vec::new();
    for folder in resolved {
        if !kept.iter().any(|outer| folder.starts_with(outer)) {
            kept.push(folder);
        }
    }
    kept
}

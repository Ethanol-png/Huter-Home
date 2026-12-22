//! The biggest files in the folders the user chose. Reads only.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::Serialize;

use crate::guard::{Fingerprint, Guard};
use crate::os;
use crate::path_serde;
use crate::run::{Control, Progress};
use crate::walk;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct LargeFile {
    #[serde(serialize_with = "path_serde::display")]
    pub path: PathBuf,
    pub bytes: u64,
    /// Less than `bytes` for compressed files, and nothing for files that are
    /// only in the cloud: removing those frees no space here.
    pub bytes_on_disk: u64,
    /// False for files in system and app folders and in encrypted drives, which
    /// Hüter only shows.
    pub can_be_picked: bool,
    #[serde(skip)]
    pub fingerprint: Fingerprint,
}

#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct LargeFiles {
    /// Biggest first.
    pub files: Vec<LargeFile>,
    pub unreadable_folders: u64,
}

/// Size, path, size on disk and last change. The size comes first so that a
/// heap of these is sorted by it.
type Found = (u64, PathBuf, u64, SystemTime);

/// Finds the `count` biggest files below `folders`.
pub fn find(folders: &[PathBuf], count: usize, guard: &Guard, control: &Control<'_>) -> LargeFiles {
    let mut biggest: BinaryHeap<Reverse<Found>> = BinaryHeap::new();
    let mut progress = Progress::default();
    let mut unreadable_folders = 0;
    for folder in crate::map::without_nested(folders) {
        unreadable_folders += walk::files(&folder, control, &|_| true, &mut |path, metadata| {
            progress.files += 1;
            progress.bytes += metadata.len();
            control.report(progress);
            let Ok(print) = Fingerprint::of(metadata) else {
                return;
            };
            if biggest.len() == count
                && biggest.peek().is_none_or(|Reverse((least, ..))| *least >= print.bytes)
            {
                return;
            }
            let on_disk = os::size_on_disk(&path, metadata);
            biggest.push(Reverse((print.bytes, path, on_disk, print.modified)));
            if biggest.len() > count {
                biggest.pop();
            }
        });
    }
    let files = biggest
        .into_sorted_vec()
        .into_iter()
        .map(|Reverse((bytes, path, bytes_on_disk, modified))| LargeFile {
            can_be_picked: guard.check_picked(&path).is_ok(),
            path,
            bytes,
            bytes_on_disk,
            fingerprint: Fingerprint { bytes, modified },
        })
        .collect();
    LargeFiles { files, unreadable_folders }
}

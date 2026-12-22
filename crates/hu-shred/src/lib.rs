//! The file shredder: overwrites files once, then deletes them.
//!
//! One pass of random data is enough on a hard disk. On SSDs and USB sticks the
//! drive itself decides where new data goes, so the old content can survive
//! where no program can reach it. [`Kind`] says which one it is, and the app
//! tells the person. Encrypting files from the start is what helps there.
//!
//! This can't be undone, so [`look`] lists exactly what would go, and [`shred`]
//! only touches what was on that list and hasn't changed since.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod guard;
mod kind;

use std::{
    fs::{self, File, Metadata},
    io::{self, Seek, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use hu_vault::local;
use serde::Serialize;
use thiserror::Error;

pub use kind::Kind;

/// Why something can't be shredded at all.
#[derive(Debug, Error)]
pub enum ShredError {
    /// The system, the whole home folder or Huter's own files.
    #[error("{0} is needed by this PC, so Hüter doesn't shred it")]
    Protected(PathBuf),
    /// Listing or reading failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// A file on the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    /// Where it is.
    pub path: PathBuf,
    /// Its size in bytes.
    pub size: u64,
    #[serde(skip)]
    modified: Option<SystemTime>,
}

/// What would be shredded.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    /// The files.
    pub files: Vec<Target>,
    /// Folders that are removed afterwards if nothing is left in them. A
    /// folder comes before what is in it.
    pub folders: Vec<PathBuf>,
    /// What is left alone, and why.
    pub skipped: Vec<(PathBuf, String)>,
    /// Total size of the files.
    pub bytes: u64,
    /// The kind of drive they are on.
    pub kind: Kind,
}

/// How far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// Bytes overwritten so far.
    pub done: u64,
    /// Bytes to overwrite.
    pub total: u64,
}

/// What happened.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    /// Files that were overwritten and deleted.
    pub shredded: u64,
    /// Their total size.
    pub bytes: u64,
    /// Files that are still there, and why.
    pub failed: Vec<(PathBuf, String)>,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

/// Lists what would be shredded. Changes nothing.
pub fn look(picked: &[PathBuf]) -> Result<Preview, ShredError> {
    let mut preview = Preview {
        files: Vec::new(),
        folders: Vec::new(),
        skipped: Vec::new(),
        bytes: 0,
        kind: Kind::of(picked),
    };
    let guard = guard::Guard::of_this_pc();
    for path in picked {
        if !guard.allows(path)? {
            return Err(ShredError::Protected(path.clone()));
        }
        let found = local::walk(path, &[]).map_err(io::Error::other)?;
        preview.skipped.extend(found.skipped);
        let mut vault: Option<PathBuf> = None;
        for (path, is_folder) in found.all {
            if vault.as_ref().is_some_and(|vault| path.starts_with(vault)) {
                continue;
            }
            if is_folder {
                // Picking a folder that happens to hold one must not cost
                // everything in it.
                if path.join("header.huter").exists() {
                    preview
                        .skipped
                        .push((path.clone(), "it's an encrypted drive or backup".to_owned()));
                    vault = Some(path);
                } else {
                    preview.folders.push(path);
                }
                continue;
            }
            match target(&path) {
                Ok(target) => preview.files.push(target),
                Err(why) => preview.skipped.push((path, why)),
            }
        }
    }
    preview.files.sort_by(|a, b| a.path.cmp(&b.path));
    preview.files.dedup();
    preview.bytes = preview.files.iter().map(|f| f.size).sum();
    Ok(preview)
}

/// Overwrites and deletes the files of a preview.
///
/// `progress` is called often; return `false` from it to stop. The file that is
/// being overwritten at that moment can't be used any more, and the report says
/// so.
pub fn shred(preview: &Preview, progress: &mut dyn FnMut(Progress) -> bool) -> Report {
    let mut report = Report::default();
    let mut so_far = Progress { done: 0, total: preview.bytes };
    for file in &preview.files {
        if !progress(so_far) {
            report.stopped = true;
            break;
        }
        let end = so_far.done + file.size;
        let result = shred_file(file, &mut |n| {
            so_far.done += n;
            let go_on = progress(so_far);
            report.stopped |= !go_on;
            go_on
        });
        so_far.done = end;
        match result {
            Ok(()) => {
                report.shredded += 1;
                report.bytes += file.size;
            }
            Err(why) => report.failed.push((file.path.clone(), why)),
        }
        if report.stopped {
            break;
        }
    }
    if !report.stopped {
        progress(so_far);
        // The deepest ones first.
        preview.folders.iter().rev().for_each(|folder| remove_if_empty(folder));
    }
    report
}

/// A file as a target, or why it isn't one.
fn target(path: &Path) -> Result<Target, String> {
    let meta = fs::symlink_metadata(path).map_err(why)?;
    if local::only_in_cloud(&meta) {
        return Err("it's only in the cloud, not on this PC".into());
    }
    if links(path, &meta).map_err(why)? > 1 {
        // Overwriting it would destroy it under its other name too.
        return Err("the same file is also in another folder".into());
    }
    if meta.permissions().readonly() {
        return Err("it's write-protected".into());
    }
    Ok(Target { path: path.to_path_buf(), size: meta.len(), modified: meta.modified().ok() })
}

fn shred_file(file: &Target, progress: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
    if target(&file.path)? != *file {
        return Err("it changed after you picked it".into());
    }
    let mut out = File::options().write(true).open(&file.path).map_err(why)?;
    let whole = overwrite(&mut out, file.size, progress)
        .map_err(|err| format!("{}, so it may be partly overwritten", why(err)))?;
    if !whole {
        return Err("it was partly overwritten when you stopped, so it can't be used".into());
    }
    // From here on the content is gone. The rest hides its size and name.
    let _ = out.set_len(0).and_then(|()| out.sync_all());
    drop(out);
    let last = hide_name(&file.path);
    fs::remove_file(&last).map_err(|err| format!("{}, but its content is gone", why(err)))
}

/// Replaces the content with random data of the same length, and waits until
/// the drive has it. Returns `false` if it was stopped.
///
/// The file doesn't change its size before that, because then the new data
/// could end up somewhere else on the drive.
fn overwrite(
    file: &mut File,
    size: u64,
    progress: &mut dyn FnMut(u64) -> bool,
) -> io::Result<bool> {
    let mut noise = vec![0; 256 * 1024];
    let mut left = size;
    file.rewind()?;
    while left > 0 {
        let n = noise.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        // Random, because a drive can store zeros without writing them.
        getrandom::fill(&mut noise[..n]).map_err(io::Error::other)?;
        file.write_all(&noise[..n])?;
        left -= n as u64;
        if !progress(n as u64) {
            return Ok(false);
        }
    }
    file.sync_all()?;
    Ok(true)
}

/// Gives a file or folder a meaningless name. Returns the name it has now.
fn hide_name(path: &Path) -> PathBuf {
    let mut random = [0; 8];
    if getrandom::fill(&mut random).is_err() {
        return path.to_path_buf();
    }
    let hidden = path.with_file_name(format!("{:016x}", u64::from_le_bytes(random)));
    if hidden.exists() || fs::rename(path, &hidden).is_err() {
        return path.to_path_buf();
    }
    hidden
}

fn remove_if_empty(folder: &Path) {
    let empty = fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none());
    if empty {
        let _ = fs::remove_dir(hide_name(folder));
    }
}

/// How many names the file has.
#[cfg(unix)]
fn links(_: &Path, meta: &Metadata) -> io::Result<u64> {
    Ok(std::os::unix::fs::MetadataExt::nlink(meta))
}

/// How many names the file has.
#[cfg(windows)]
fn links(path: &Path, _: &Metadata) -> io::Result<u64> {
    let file = winapi_util::Handle::from_path(path)?;
    Ok(winapi_util::file::information(&file)?.number_of_links())
}

/// The reason in words that fit after "couldn't be shredded:".
fn why(err: io::Error) -> String {
    /// Windows: another program has the file, or a part of it, for itself.
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    match (err.kind(), err.raw_os_error()) {
        (_, Some(SHARING_VIOLATION | LOCK_VIOLATION)) if cfg!(windows) => {
            "another program is using it".into()
        }
        (io::ErrorKind::PermissionDenied, _) => {
            "it's write-protected or belongs to someone else".into()
        }
        (io::ErrorKind::NotFound, _) => "it's gone already".into(),
        _ => err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn overwriting_leaves_nothing_of_the_old_content_and_keeps_the_size() {
        for size in [0, 1, 700, 4096, 256 * 1024 + 1, 1_000_000] {
            let mut file = tempfile::tempfile().unwrap();
            let old: Vec<u8> = b"secret! ".iter().copied().cycle().take(size).collect();
            file.write_all(&old).unwrap();
            let mut seen = 0;
            let whole = overwrite(&mut file, size as u64, &mut |n| {
                seen += n;
                true
            });
            assert!(whole.unwrap());
            assert_eq!(seen, size as u64);
            let mut now = Vec::new();
            file.rewind().unwrap();
            file.read_to_end(&mut now).unwrap();
            assert_eq!(now.len(), size);
            assert!(!now.windows(8).any(|w| w == b"secret! "));
            // Every part was written, not only the start.
            for (old, now) in old.chunks(4096).zip(now.chunks(4096)) {
                assert!(old.len() < 16 || old != now);
            }
        }
    }
}

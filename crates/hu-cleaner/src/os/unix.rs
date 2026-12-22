//! Linux and macOS. The cleaner has no rules here yet; this side exists for
//! large files, duplicates, the disk map and the shared tests.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, OFlags, RenameFlags};

use crate::guard::{CheckedFile, Fingerprint, SkipReason};
use crate::locations::Locations;

pub(crate) fn locations() -> Locations {
    Locations::default()
}

pub(crate) fn is_link(metadata: &Metadata) -> bool {
    metadata.is_symlink()
}

pub(crate) fn is_cloud_only(_: &Metadata) -> bool {
    false
}

pub(crate) fn means_in_use(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::ResourceBusy
}

/// Unix doesn't lock open files, so this can't be told from the lock file.
pub(crate) fn is_held_open(_: &Path) -> bool {
    false
}

pub(crate) fn size_on_disk(_: &Path, metadata: &Metadata) -> u64 {
    metadata.blocks() * 512
}

/// Identifies the file itself, whatever name it is reached by.
pub(crate) fn file_identity(path: &Path) -> io::Result<(u64, u128)> {
    let metadata = fs::symlink_metadata(path)?;
    Ok((metadata.dev(), metadata.ino().into()))
}

pub(crate) fn free_space(folder: &Path) -> io::Result<u64> {
    let stats = rustix::fs::statvfs(folder)?;
    Ok(stats.f_bavail * stats.f_frsize)
}

/// A file that is open and proven to be the one that was checked.
pub(crate) struct Claimed {
    path: PathBuf,
    file: File,
}

impl Claimed {
    pub(crate) fn new(checked: &CheckedFile) -> Result<Self, SkipReason> {
        let nofollow = OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(nofollow.bits() as i32)
            .open(checked.path())?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || Fingerprint::of(&metadata)? != checked.fingerprint() {
            return Err(SkipReason::Changed);
        }
        if fs::canonicalize(checked.path())? != checked.path() {
            return Err(SkipReason::Link);
        }
        Ok(Self { path: checked.path().to_owned(), file })
    }

    pub(crate) fn file(&mut self) -> &mut File {
        &mut self.file
    }

    /// Fails with `CrossesDevices` if `to` is on another drive and with
    /// `AlreadyExists` rather than replacing a file.
    pub(crate) fn rename(&self, to: &Path) -> io::Result<()> {
        match rustix::fs::renameat_with(CWD, &self.path, CWD, to, RenameFlags::NOREPLACE) {
            // Not every file system knows "don't replace". A second name for the
            // file is just as careful: creating it fails if the name is taken.
            Err(rustix::io::Errno::INVAL | rustix::io::Errno::NOSYS) => {
                fs::hard_link(&self.path, to)?;
                fs::remove_file(&self.path)
            }
            result => Ok(result?),
        }
    }

    pub(crate) fn delete(self) -> io::Result<()> {
        fs::remove_file(&self.path)
    }
}

pub(crate) fn recycle_bin_size() -> io::Result<(u64, u64)> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn empty_recycle_bin() -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

//! Opening a file so that what is checked is what is taken.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// Opens a file without following a link at its end. On Windows no other
/// program can write to it while it is open, and it can only be opened if no
/// program is writing to it now.
pub(crate) fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const SHARE_READ: u32 = 1;
        // Lets `remove` below open it a second time.
        const SHARE_DELETE: u32 = 4;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.share_mode(SHARE_READ | SHARE_DELETE).custom_flags(OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    // With the flags above, a link opens as itself or not at all.
    if metadata.is_file() && !metadata.is_symlink() {
        Ok(file)
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "it isn't an ordinary file"))
    }
}

/// Deletes `path`, which `file` was opened from.
pub(crate) fn remove(path: &Path, file: File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let (opened, now) = (file.metadata()?, std::fs::symlink_metadata(path)?);
        if (opened.dev(), opened.ino()) != (now.dev(), now.ino()) {
            return Err(io::Error::other("another file took its place"));
        }
    }
    #[cfg(windows)]
    {
        // Windows refuses to delete read-only files.
        let mut permissions = file.metadata()?.permissions();
        if permissions.readonly() {
            #[allow(clippy::permissions_set_readonly_false)] // Only affects Unix.
            permissions.set_readonly(false);
            std::fs::set_permissions(path, permissions)?;
        }
    }
    std::fs::remove_file(path)?;
    drop(file);
    Ok(())
}

/// Makes sure a new file survives a power cut. Windows does this by itself.
pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    if cfg!(unix) { File::open(folder)?.sync_all() } else { Ok(()) }
}

//! Writing files so that pulling the stick out never leaves half of one.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

/// Writes `bytes` to a side file, makes sure it reached the drive, then
/// moves it into place.
pub(crate) fn replace(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let side = target.with_extension("new");
    let mut file = File::create(&side)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    rename(&side, target)
}

/// Gives a finished file its name, so that it is there under that name even if
/// the stick is pulled out right after.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)?;
    // On FAT32, Linux writes the new name down as an empty file, and fills in
    // where its content is only when the file itself is written out again.
    match File::options().write(true).open(to) {
        Ok(file) => file.sync_all()?,
        // On Windows a virus scanner may be holding a new file for a moment.
        Err(_) if cfg!(windows) => {}
        Err(err) => return Err(err),
    }
    sync_parent(to);
    Ok(())
}

/// Makes sure a rename reached the drive. Windows has no way to ask this for a
/// folder; there, a lost rename is caught by the backup copies instead.
pub(crate) fn sync_parent(path: &Path) {
    if cfg!(unix)
        && let Some(dir) = path.parent().and_then(|p| File::open(p).ok())
    {
        let _ = dir.sync_all();
    }
}

/// Deletes a file, and doesn't mind if it was already gone.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Reads a whole file, refusing ones that are larger than they should be.
pub(crate) fn read_limited(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file is too large"));
    }
    Ok(bytes)
}

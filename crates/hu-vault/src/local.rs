//! Files on this PC: finding what to encrypt, and names for what comes out.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Result, VaultError, VaultPath};

/// A relative path on this PC as a name in a vault. `None` if it can't be one.
pub fn to_vault(local: &Path) -> Option<VaultPath> {
    let parts: Option<Vec<&str>> = local
        .components()
        .map(|part| match part {
            std::path::Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    VaultPath::new(&parts?.join("/")).ok()
}

/// Folders that Windows and macOS put on every drive.
const SYSTEM_FOLDERS: [&str; 5] =
    ["System Volume Information", "$RECYCLE.BIN", ".Trashes", ".Spotlight-V100", ".fseventsd"];

/// What [`walk`] found.
#[derive(Debug, Default)]
pub struct Found {
    /// Files, and folders (`true`). A folder comes before what is in it.
    pub all: Vec<(PathBuf, bool)>,
    /// What was left alone, and why.
    pub skipped: Vec<(PathBuf, String)>,
}

/// Lists `source` and everything under it, without following links. Leaves out
/// the folders in `except`, which must be canonical, and those that systems
/// put on every drive.
pub fn walk(source: &Path, except: &[PathBuf]) -> Result<Found> {
    let mut found = Found::default();
    collect(source, except, &mut found)?;
    Ok(found)
}

fn collect(source: &Path, except: &[PathBuf], found: &mut Found) -> Result<()> {
    let kind = fs::symlink_metadata(source)?.file_type();
    if kind.is_symlink() {
        found.skipped.push((source.to_path_buf(), "it is a link, not a file".into()));
    } else if kind.is_file() {
        found.all.push((source.to_path_buf(), false));
    } else if kind.is_dir() {
        let system = source
            .file_name()
            .is_some_and(|n| SYSTEM_FOLDERS.iter().any(|s| n.eq_ignore_ascii_case(s)));
        if system || fs::canonicalize(source).is_ok_and(|real| except.contains(&real)) {
            return Ok(());
        }
        found.all.push((source.to_path_buf(), true));
        match read_dir_or_empty(source) {
            Ok(entries) => {
                for entry in entries {
                    collect(&entry, except, found)?;
                }
            }
            Err(err) => found.skipped.push((source.to_path_buf(), err.to_string())),
        }
    } else {
        found.skipped.push((source.to_path_buf(), "it isn't an ordinary file".into()));
    }
    Ok(())
}

/// What's in a folder, sorted; nothing if it isn't a folder.
pub(crate) fn read_dir_or_empty(dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(dir) {
        Err(err)
            if matches!(err.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) =>
        {
            return Ok(Vec::new());
        }
        other => other?,
    };
    let mut paths = entries.map(|e| Ok(e?.path())).collect::<io::Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

/// `cat.jpg`, or `cat (2).jpg` if that is taken, and so on.
pub fn unused(wanted: &Path) -> Result<PathBuf> {
    if fs::symlink_metadata(wanted).is_err() {
        return Ok(wanted.to_path_buf());
    }
    let stem = wanted.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ending =
        wanted.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    (2u32..10_000)
        .map(|n| wanted.with_file_name(format!("{stem} ({n}){ending}")))
        .find(|path| fs::symlink_metadata(path).is_err())
        .ok_or(VaultError::Exists(wanted.display().to_string()))
}

/// Whether a sync app keeps the content online. Reading it would download it.
#[cfg(windows)]
pub fn only_in_cloud(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const RECALL_ON_OPEN: u32 = 0x0004_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    meta.file_attributes() & (RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

/// Whether a sync app keeps the content online. Reading it would download it.
#[cfg(not(windows))]
pub fn only_in_cloud(_: &fs::Metadata) -> bool {
    false
}

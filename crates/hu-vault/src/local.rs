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

/// Whether `path` is `folder` or somewhere inside it. Both must exist.
pub fn is_within(path: &Path, folder: &Path) -> io::Result<bool> {
    Ok(fs::canonicalize(path)?.starts_with(fs::canonicalize(folder)?))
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
    let meta = fs::symlink_metadata(source)?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        // Windows puts links such as `My Music` in Documents, for programs
        // from long ago. There is nothing in them, and nobody made them.
        if !is_windows_own(&meta) {
            found.skipped.push((source.to_path_buf(), "it is a link, not a file".into()));
        }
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

/// Whether Windows marked it both hidden and part of the system.
fn is_windows_own(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const HIDDEN_AND_SYSTEM: u32 = 0x2 | 0x4;
        meta.file_attributes() & HIDDEN_AND_SYSTEM == HIDDEN_AND_SYSTEM
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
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

#[cfg(all(test, windows))]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn windows_own_hidden_links_are_passed_over_and_other_links_are_named() {
        let dir = tempfile::tempdir().unwrap();
        let documents = dir.path().join("Documents");
        let music = dir.path().join("Music");
        fs::create_dir_all(&documents).unwrap();
        fs::create_dir(&music).unwrap();
        fs::write(music.join("song.mp3"), b"la").unwrap();
        let run = |line: &[&std::ffi::OsStr]| {
            assert!(Command::new("cmd").arg("/c").args(line).status().unwrap().success());
        };
        // Junctions, which need no rights: one as Windows makes them, one not.
        let (theirs, mine) = (documents.join("My Music"), documents.join("Shortcut"));
        for link in [&theirs, &mine] {
            run(&["mklink".as_ref(), "/J".as_ref(), link.as_ref(), music.as_ref()]);
        }
        run(&["attrib".as_ref(), "+h".as_ref(), "+s".as_ref(), theirs.as_ref(), "/L".as_ref()]);

        let found = walk(&documents, &[]).unwrap();
        assert_eq!(found.all, [(documents.clone(), true)]);
        let skipped: Vec<_> = found.skipped.iter().map(|(path, _)| path.clone()).collect();
        assert_eq!(skipped, [mine]);
    }
}

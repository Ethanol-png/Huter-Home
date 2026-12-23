//! What lies on a stick beside its encrypted drive, readable by anyone.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::VAULT_FOLDER;

/// What belongs beside a drive: Hüter's own folders, the travelling app, and
/// what the systems put on every stick.
const LEFT_ALONE: [&str; 11] = [
    VAULT_FOLDER,
    "Huter Backup",
    "Open Huter Drive.exe",
    "Open Huter Drive",
    "Open Huter Drive.new",
    "System Volume Information",
    "$RECYCLE.BIN",
    ".Trashes",
    ".Spotlight-V100",
    ".fseventsd",
    "lost+found",
];

/// The files and folders at the top of `stick` that aren't encrypted, sorted.
/// Only reads their names. Links aren't listed: they hold nothing.
pub fn beside(stick: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(stick)? {
        let entry = entry?;
        let name = entry.file_name();
        let ours = LEFT_ALONE.iter().any(|left| name.eq_ignore_ascii_case(left));
        if !ours && !entry.file_type()?.is_symlink() {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// The same, as names to show. Nothing if they can't be read.
pub fn names(stick: &Path) -> Vec<String> {
    beside(stick)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_persons_own_things_are_named() {
        let stick = tempfile::tempdir().unwrap();
        for folder in ["Huter Drive", "HUTER BACKUP", "System Volume Information", "Photos"] {
            fs::create_dir(stick.path().join(folder)).unwrap();
        }
        for file in ["Open Huter Drive.exe", "Open Huter Drive", "notes.txt"] {
            fs::write(stick.path().join(file), b"x").unwrap();
        }
        let names: Vec<_> = beside(stick.path())
            .unwrap()
            .into_iter()
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Photos", "notes.txt"]);
    }
}

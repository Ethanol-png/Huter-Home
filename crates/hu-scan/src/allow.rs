//! Files the person said are fine. They are named by fingerprint, so a changed
//! file is checked again.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::hashes::{Sha, from_hex, to_hex};

#[derive(Clone, Debug)]
pub struct AllowList {
    file: PathBuf,
    allowed: BTreeSet<Sha>,
}

impl AllowList {
    /// No file yet means nothing is allowed yet. A damaged file is an error.
    pub fn open(file: &Path) -> io::Result<Self> {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        let allowed = text
            .lines()
            .map(|line| {
                from_hex(line).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "the list of allowed files is damaged",
                    )
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(Self { file: file.to_owned(), allowed })
    }

    pub fn contains(&self, sha: &Sha) -> bool {
        self.allowed.contains(sha)
    }

    pub fn len(&self) -> usize {
        self.allowed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty()
    }

    pub fn allow(&mut self, sha: Sha) -> io::Result<()> {
        if self.allowed.insert(sha) { self.save() } else { Ok(()) }
    }

    pub fn forget(&mut self, sha: &Sha) -> io::Result<()> {
        if self.allowed.remove(sha) { self.save() } else { Ok(()) }
    }

    /// Replaces the file in one step, so a power cut can't leave half of it.
    fn save(&self) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = self.file.with_extension("new");
        let mut writer = std::fs::File::create(&new)?;
        for sha in &self.allowed {
            writeln!(writer, "{}", to_hex(sha))?;
        }
        writer.sync_all()?;
        drop(writer);
        std::fs::rename(new, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashes::sha256;

    #[test]
    fn remembers_across_restarts_and_forgets() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("new/allowed.txt");
        let mut list = AllowList::open(&file).unwrap();
        list.allow(sha256(b"mine")).unwrap();
        let mut list = AllowList::open(&file).unwrap();
        assert!(list.contains(&sha256(b"mine")));
        assert!(!list.contains(&sha256(b"other")));
        list.forget(&sha256(b"mine")).unwrap();
        assert!(AllowList::open(&file).unwrap().is_empty());
        std::fs::write(&file, "nonsense").unwrap();
        assert!(AllowList::open(&file).is_err());
    }
}

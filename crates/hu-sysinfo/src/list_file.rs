//! A short list kept in one local JSON file.

use std::io::{self, Write};
use std::marker::PhantomData;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Clone, Debug)]
pub struct ListFile<T> {
    file: PathBuf,
    /// Older entries make way for new ones.
    keep: usize,
    entries: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> ListFile<T> {
    pub fn new(file: PathBuf, keep: usize) -> Self {
        Self { file, keep, entries: PhantomData }
    }

    /// Oldest first. No file yet means no entries yet; a damaged file is an
    /// error, never an empty list.
    pub fn read(&self) -> io::Result<Vec<T>> {
        match std::fs::read(&self.file) {
            Ok(content) => Ok(serde_json::from_slice(&content)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    pub fn add(&self, entry: T) -> io::Result<()> {
        let mut entries = self.read()?;
        entries.push(entry);
        let surplus = entries.len().saturating_sub(self.keep);
        entries.drain(..surplus);
        self.write(&entries)
    }

    /// Replaces the file in one step, so a power cut can't leave half of it.
    pub fn write(&self, entries: &[T]) -> io::Result<()> {
        let folder = self.file.parent().ok_or(io::ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(folder)?;
        let new = self.file.with_extension("new");
        let mut writer = std::fs::File::create(&new)?;
        writer.write_all(&serde_json::to_vec(entries)?)?;
        writer.sync_all()?;
        drop(writer);
        std::fs::rename(new, &self.file)
    }

    pub fn clear(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

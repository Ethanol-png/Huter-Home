use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use hu_core::UndoRecord;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;

/// How far a change got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// Written before the change is made. If it is still there at the next
    /// start, the change was interrupted.
    Started,
    Finished,
}

/// One change, with what it takes to put it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub stage: Stage,
    pub params: Value,
    /// `fix_id` is the name of the action.
    pub record: UndoRecord,
}

/// The undo history: a folder with one small JSON file per change.
///
/// The service puts back whatever is written here, with full rights. So its
/// folder must only be writable by the system and administrators, which whoever
/// makes the folder has to see to.
#[derive(Debug)]
pub struct Journal {
    folder: PathBuf,
}

impl Journal {
    /// Uses an existing folder.
    pub fn open(folder: impl Into<PathBuf>) -> io::Result<Self> {
        let folder = folder.into();
        if !fs::metadata(&folder)?.is_dir() {
            return Err(io::Error::from(io::ErrorKind::NotADirectory));
        }
        Ok(Self { folder })
    }

    /// Ids sort by time, and don't repeat even if the clock is set back.
    pub(crate) fn new_id(&self) -> String {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        loop {
            let millis = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
            let count = COUNTER.fetch_add(1, Ordering::Relaxed) & 0xffff;
            let id = format!("{millis:012x}{count:04x}");
            if !self.path(&id).exists() {
                return id;
            }
        }
    }

    /// Writes an entry so that a power cut leaves either the old one or the new
    /// one, never half of one.
    pub fn write(&self, entry: &Entry) -> io::Result<()> {
        let path = self.path_of(&entry.record.id)?;
        let draft = path.with_extension("new");
        let mut file = File::create(&draft)?;
        file.write_all(&serde_json::to_vec_pretty(entry)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&draft, &path)?;
        self.sync_folder()
    }

    pub fn remove(&self, id: &str) -> io::Result<()> {
        fs::remove_file(self.path_of(id)?)?;
        self.sync_folder()
    }

    /// `None` if there is no such change.
    pub fn read(&self, id: &str) -> io::Result<Option<Entry>> {
        let Ok(path) = self.path_of(id) else { return Ok(None) };
        match fs::read(path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Every change, newest first. An entry that can't be read is left where it
    /// is, and the rest are still listed.
    pub fn all(&self) -> io::Result<Vec<Entry>> {
        let mut entries: Vec<Entry> = fs::read_dir(&self.folder)?
            .filter_map(|file| {
                let path = file.ok()?.path();
                let id = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "json").then(|| self.read(&id).ok().flatten())?
            })
            .collect();
        entries.sort_by(|a, b| b.record.id.cmp(&a.record.id));
        Ok(entries)
    }

    fn path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }

    /// An id from outside could be a path to somewhere else.
    fn path_of(&self, id: &str) -> io::Result<PathBuf> {
        if id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(self.path(id))
        } else {
            Err(io::Error::from(io::ErrorKind::InvalidInput))
        }
    }

    /// Makes a rename survive a power cut. Windows does this by itself and
    /// can't open a folder this way.
    fn sync_folder(&self) -> io::Result<()> {
        if cfg!(windows) { Ok(()) } else { open_folder(&self.folder)?.sync_all() }
    }
}

fn open_folder(folder: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).open(folder)
}

//! The holding area: where cleaned files wait for seven days.
//!
//! Each clean makes one batch, a folder with a manifest and the files:
//!
//! ```text
//! <holding area>/<batch id>/manifest.jsonl
//! <holding area>/<batch id>/files/0
//! <holding area>/<batch id>/files/1
//! ```
//!
//! The manifest is written and flushed to disk **before** the first file moves
//! and never changes afterwards. Whether a file is held is read from the disk:
//! it is, if `files/<number>` exists. So a crash or a power cut at any moment
//! leaves nothing that the next start can't work out. The format is specified
//! in `docs/formats/holding-area.md`.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::guard::{CheckedFile, Fingerprint, SkipReason};
use crate::os::{self, Claimed};
use crate::path_serde::{self, readable};
use crate::run::{Control, Progress, Skipped};

/// How long files wait before [`HoldingArea::purge_expired`] removes them.
pub const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

const VERSION: u32 = 1;
const MANIFEST: &str = "manifest.jsonl";
const FILES: &str = "files";

/// Names a batch. Always sixteen hexadecimal digits, so it can't be a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", type = "string"))]
pub struct BatchId(u64);

impl std::fmt::Display for BatchId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl From<BatchId> for String {
    fn from(id: BatchId) -> Self {
        id.to_string()
    }
}

impl FromStr for BatchId {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let valid =
            text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        valid
            .then(|| u64::from_str_radix(text, 16).ok())
            .flatten()
            .map(Self)
            .ok_or("a batch id is sixteen hexadecimal digits")
    }
}

impl TryFrom<String> for BatchId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Header {
    version: u32,
    id: BatchId,
    /// Seconds since 1970, UTC.
    created: u64,
    reason: Reason,
}

/// What made a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "BatchReason"))]
pub enum Reason {
    Junk,
    Duplicates,
    LargeFiles,
    /// What an uninstalled app left behind.
    Leftovers,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    number: u64,
    /// Files with the same unit move and come back together.
    unit: u64,
    rule: String,
    #[serde(with = "path_serde")]
    path: PathBuf,
    bytes: u64,
}

/// A file waiting in the holding area.
#[derive(Clone, Debug, Serialize)]
pub struct HeldFile {
    pub number: u64,
    pub rule: String,
    #[serde(serialize_with = "path_serde::display")]
    pub path: PathBuf,
    pub bytes: u64,
}

/// One clean, as the undo screen shows it.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Batch {
    pub id: BatchId,
    pub reason: Reason,
    /// Seconds since 1970, UTC.
    pub created: u64,
    pub expires: u64,
    pub files: u64,
    pub bytes: u64,
}

/// What happened to a batch of files.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Moved {
    pub batch: Option<BatchId>,
    pub files: u64,
    pub bytes: u64,
    pub skipped: Vec<Skipped>,
    /// The user pressed Stop. What had moved by then is in the batch.
    pub stopped: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Restored {
    pub files: u64,
    pub bytes: u64,
    /// Still in the holding area.
    pub skipped: Vec<Skipped>,
}

/// What to do when a file's old place has been taken by a new file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IfTaken {
    /// Leave both where they are and say so.
    #[default]
    Skip,
    /// Restore next to it as "name (restored).ext".
    KeepBoth,
}

/// Files to move together or not at all, such as a database and its journal.
pub(crate) struct Unit {
    pub rule: String,
    pub files: Vec<PathBuf>,
}

pub(crate) type Recheck<'a> = dyn Fn(usize, &Path) -> Result<CheckedFile, SkipReason> + 'a;

#[derive(Clone, Debug)]
pub struct HoldingArea {
    folder: PathBuf,
}

impl HoldingArea {
    /// Opens the holding area, making its folder if needed.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        Ok(Self { folder: fs::canonicalize(folder)? })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Moves `units` into a new batch. `recheck` runs right before each file
    /// moves and gets the unit's index.
    pub(crate) fn hold(
        &self,
        reason: Reason,
        units: &[Unit],
        recheck: &Recheck<'_>,
        control: &Control<'_>,
        now: SystemTime,
    ) -> io::Result<Moved> {
        let mut moved = Moved::default();
        let records = self.plan(units, recheck, &mut moved.skipped);
        if control.stopped() {
            // Checks that were cut short say nothing about the files.
            return Ok(Moved { stopped: true, ..Moved::default() });
        }
        if records.is_empty() {
            return Ok(moved);
        }
        let id = self.start_batch(reason, &records, now)?;
        let files = self.batch_folder(id).join(FILES);
        let mut progress = Progress {
            total_files: Some(records.len() as u64),
            total_bytes: Some(records.iter().map(|record| record.bytes).sum()),
            ..Progress::default()
        };

        for unit in records.chunk_by(|a, b| a.unit == b.unit) {
            if control.stopped() {
                moved.stopped = true;
                break;
            }
            match hold_unit(unit, &files, recheck) {
                Ok(bytes) => {
                    moved.files += unit.len() as u64;
                    moved.bytes += bytes;
                }
                Err(skipped) => moved.skipped.push(skipped),
            }
            progress.files += unit.len() as u64;
            progress.bytes += unit.iter().map(|record| record.bytes).sum::<u64>();
            control.report(progress);
        }

        if moved.files == 0 {
            self.remove_batch_folder(id)?;
        } else {
            moved.batch = Some(id);
        }
        Ok(moved)
    }

    /// Leaves out units with a file that no longer passes its checks.
    fn plan(
        &self,
        units: &[Unit],
        recheck: &Recheck<'_>,
        skipped: &mut Vec<Skipped>,
    ) -> Vec<Record> {
        let mut records = Vec::new();
        for (index, unit) in units.iter().enumerate() {
            let checked: Result<Vec<CheckedFile>, Skipped> = unit
                .files
                .iter()
                .map(|path| {
                    recheck(index, path).map_err(|reason| Skipped { path: path.clone(), reason })
                })
                .collect();
            match checked {
                Ok(files) => {
                    for file in files {
                        records.push(Record {
                            number: records.len() as u64,
                            unit: index as u64,
                            rule: unit.rule.clone(),
                            bytes: file.fingerprint().bytes,
                            path: file.path().to_owned(),
                        });
                    }
                }
                Err(problem) => skipped.push(problem),
            }
        }
        records
    }

    fn start_batch(
        &self,
        reason: Reason,
        records: &[Record],
        now: SystemTime,
    ) -> io::Result<BatchId> {
        let created = seconds(now);
        // Batches made in the same second get neighbouring ids; `create_dir`
        // fails on a taken name, so no batch can overwrite another.
        let mut id = BatchId(created << 16);
        let folder = loop {
            let folder = self.batch_folder(id);
            match fs::create_dir(&folder) {
                Ok(()) => break folder,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => id.0 += 1,
                Err(error) => return Err(error),
            }
        };
        fs::create_dir(folder.join(FILES))?;
        let mut manifest = BufWriter::new(File::create_new(folder.join(MANIFEST))?);
        let header = Header { version: VERSION, id, created, reason };
        write_line(&mut manifest, &header)?;
        for record in records {
            write_line(&mut manifest, record)?;
        }
        manifest.into_inner()?.sync_all()?;
        Ok(id)
    }

    /// Every batch that still holds something, newest first.
    pub fn batches(&self) -> io::Result<Vec<Batch>> {
        let mut batches = Vec::new();
        for entry in fs::read_dir(&self.folder)?.flatten() {
            let Some(id) = entry.file_name().to_str().and_then(|name| name.parse().ok()) else {
                continue;
            };
            // A manifest that can't be read is skipped, never cleaned up: the
            // files next to it may be the only copy.
            let Ok((header, records)) = self.read(id) else {
                continue;
            };
            if records.is_empty() {
                continue;
            }
            batches.push(Batch {
                id,
                reason: header.reason,
                created: header.created,
                expires: header.created + KEEP_FOR.as_secs(),
                files: records.len() as u64,
                bytes: records.iter().map(|record| record.bytes).sum(),
            });
        }
        batches.sort_by_key(|batch| std::cmp::Reverse(batch.id));
        Ok(batches)
    }

    /// What a batch holds right now.
    pub fn files(&self, id: BatchId) -> io::Result<Vec<HeldFile>> {
        let (_, records) = self.read(id)?;
        Ok(records
            .into_iter()
            .map(|record| HeldFile {
                number: record.number,
                rule: record.rule,
                path: record.path,
                bytes: record.bytes,
            })
            .collect())
    }

    /// Puts files back. `only` limits it to these numbers; files that belong
    /// together come back together.
    pub fn restore(
        &self,
        id: BatchId,
        only: Option<&BTreeSet<u64>>,
        if_taken: IfTaken,
    ) -> io::Result<Restored> {
        let (_, records) = self.read(id)?;
        let files = self.batch_folder(id).join(FILES);
        let wanted: BTreeSet<u64> = records
            .iter()
            .filter(|record| only.is_none_or(|only| only.contains(&record.number)))
            .map(|record| record.unit)
            .collect();
        let mut restored = Restored::default();
        for record in records.iter().filter(|record| wanted.contains(&record.unit)) {
            match restore_file(&files.join(record.number.to_string()), record, if_taken) {
                Ok(()) => {
                    restored.files += 1;
                    restored.bytes += record.bytes;
                }
                Err(reason) => restored.skipped.push(Skipped { path: record.path.clone(), reason }),
            }
        }
        if self.read(id)?.1.is_empty() {
            self.remove_batch_folder(id)?;
        }
        Ok(restored)
    }

    /// Deletes a batch for good, to free the space now. Returns the bytes freed.
    pub fn delete_forever(&self, id: BatchId) -> io::Result<u64> {
        let (_, records) = self.read(id)?;
        self.remove_batch_folder(id)?;
        Ok(records.iter().map(|record| record.bytes).sum())
    }

    /// Deletes batches older than [`KEEP_FOR`]. Returns the bytes freed.
    ///
    /// A batch from the future means the clock was changed, so it stays.
    pub fn purge_expired(&self, now: SystemTime) -> io::Result<u64> {
        let now = seconds(now);
        let mut freed = 0;
        for batch in self.batches()? {
            if now >= batch.expires {
                freed += self.delete_forever(batch.id)?;
            }
        }
        Ok(freed)
    }

    fn batch_folder(&self, id: BatchId) -> PathBuf {
        self.folder.join(id.to_string())
    }

    fn remove_batch_folder(&self, id: BatchId) -> io::Result<()> {
        // `BatchId` can't spell a path, and this never follows links.
        fs::remove_dir_all(self.batch_folder(id))
    }

    /// The header and the records whose files are still held.
    fn read(&self, id: BatchId) -> io::Result<(Header, Vec<Record>)> {
        let folder = self.batch_folder(id);
        let mut lines = BufReader::new(File::open(folder.join(MANIFEST))?).lines();
        let first = lines.next().ok_or(io::ErrorKind::UnexpectedEof)??;
        let header: Header = serde_json::from_str(&first)?;
        if header.version != VERSION || header.id != id {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let files = folder.join(FILES);
        let mut held = Vec::new();
        for line in lines {
            let record: Record = serde_json::from_str(&line?)?;
            if fs::symlink_metadata(files.join(record.number.to_string())).is_ok() {
                held.push(record);
            }
        }
        Ok((header, held))
    }
}

/// Moves one unit, or puts back what had moved if any part fails.
fn hold_unit(unit: &[Record], files: &Path, recheck: &Recheck<'_>) -> Result<u64, Skipped> {
    let mut bytes = 0;
    for (done, record) in unit.iter().enumerate() {
        let target = files.join(record.number.to_string());
        let result = recheck(record.unit as usize, &record.path)
            .and_then(|checked| move_file(&checked, &target));
        if let Err(reason) = result {
            for earlier in &unit[..done] {
                // If even this fails the file stays held, and can be restored.
                let _ =
                    restore_file(&files.join(earlier.number.to_string()), earlier, IfTaken::Skip);
            }
            return Err(Skipped { path: record.path.clone(), reason });
        }
        bytes += record.bytes;
    }
    Ok(bytes)
}

fn restore_file(held: &Path, record: &Record, if_taken: IfTaken) -> Result<(), SkipReason> {
    let metadata = fs::symlink_metadata(held)?;
    if !metadata.is_file() || os::is_link(&metadata) {
        return Err(SkipReason::Link);
    }
    let checked = CheckedFile::held(held.to_owned(), Fingerprint::of(&metadata)?);
    let parent = record.path.parent().ok_or(SkipReason::NotAllowed)?;
    // If a folder on the way has become a link since, the file would land
    // somewhere the user didn't have it. Look before making any folders.
    let existing = parent
        .ancestors()
        .find(|folder| fs::symlink_metadata(folder).is_ok())
        .ok_or(SkipReason::Gone)?;
    if fs::canonicalize(existing)? != existing {
        return Err(SkipReason::Link);
    }
    fs::create_dir_all(parent)?;
    match move_file(&checked, &record.path) {
        Err(SkipReason::NameTaken) if if_taken == IfTaken::KeepBoth => {
            move_file(&checked, &free_name(&record.path)?)
        }
        result => result,
    }
}

fn free_name(path: &Path) -> Result<PathBuf, SkipReason> {
    let stem = path.file_stem().unwrap_or_default();
    (1..1000)
        .map(|number| {
            let mut name = stem.to_owned();
            name.push(match number {
                1 => " (restored)".to_owned(),
                _ => format!(" (restored {number})"),
            });
            if let Some(extension) = path.extension() {
                name.push(".");
                name.push(extension);
            }
            path.with_file_name(name)
        })
        .find(|candidate| fs::symlink_metadata(candidate).is_err())
        .ok_or(SkipReason::NameTaken)
}

/// Moves a file without ever replacing another one. Across drives it copies,
/// compares, and only then removes the original.
pub(crate) fn move_file(from: &CheckedFile, to: &Path) -> Result<(), SkipReason> {
    let mut claimed = Claimed::new(from)?;
    match claimed.rename(to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
        result => return Ok(result?),
    }

    let folder = to.parent().ok_or(SkipReason::NotAllowed)?;
    if os::free_space(folder)? < from.fingerprint().bytes.saturating_add(SPARE_SPACE) {
        return Err(SkipReason::NotEnoughSpace);
    }
    let mut copy = File::options().read(true).write(true).create_new(true).open(to)?;
    let copied = copy_and_compare(claimed.file(), &mut copy, from.fingerprint());
    drop(copy);
    if let Err(error) = copied.and_then(|()| claimed.delete()) {
        fs::remove_file(to)?;
        return Err(error.into());
    }
    Ok(())
}

/// Left free on the target drive when files are copied there.
const SPARE_SPACE: u64 = 1 << 30;

fn copy_and_compare(from: &mut File, to: &mut File, expected: Fingerprint) -> io::Result<()> {
    let mut original = blake3::Hasher::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let length = from.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        original.update(&buffer[..length]);
        to.write_all(&buffer[..length])?;
    }
    to.set_modified(expected.modified)?;
    to.sync_all()?;
    to.rewind()?;
    let mut written = blake3::Hasher::new();
    written.update_reader(to)?;
    if original.finalize() != written.finalize() {
        return Err(io::Error::other("the copy didn't match the original"));
    }
    Ok(())
}

fn write_line(to: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *to, value)?;
    to.write_all(b"\n")
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

impl std::fmt::Display for HeldFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&readable(&self.path))
    }
}

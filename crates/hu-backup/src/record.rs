//! What this PC remembers about its backups, and the "last backup" check.
//!
//! The record holds no secrets: the folders to back up, where the backup is,
//! and when it was last made. It never leaves the PC.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::{Deserialize, Serialize};

/// A backup older than this is worth a reminder.
const OLD_AFTER_DAYS: u64 = 30;

/// Where backups go, and what goes into them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The folders to back up. `None` until the person changes the suggestion.
    pub folders: Option<Vec<PathBuf>>,
    /// The backup folder that was opened last.
    pub place: Option<PathBuf>,
    /// The last backup that finished.
    pub last: Option<LastBackup>,
}

/// The last backup that finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastBackup {
    /// The backup's name.
    pub name: String,
    /// When it was made, in seconds since 1970.
    pub made: u64,
    /// Number of files in it.
    pub files: u64,
    /// How many files or folders were left out.
    pub skipped: u64,
    /// Whether the file that was read back afterwards matched. `None` if there
    /// was none to read.
    pub intact: Option<bool>,
}

impl Record {
    /// Reads the record. A PC without one gets an empty one.
    pub fn load(file: &Path) -> io::Result<Self> {
        match fs::read(file) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    /// Replaces the record in one step, so that it is never half written.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = file.with_added_extension("new");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&new, file)
    }
}

/// Looks at when the last backup was made. It only reads the record: the drive
/// itself is usually not plugged in, and locked.
pub struct LastBackupCheck {
    /// Where the record is. `None` if this PC has no place for it.
    pub record: Option<PathBuf>,
}

impl LastBackupCheck {
    fn look(&self, now: u64) -> (Status, TextRef, Option<LastBackup>) {
        let record = self.record.as_deref().map(Record::load);
        let Some(Ok(record)) = record else {
            return (Status::Unknown, "drive.backup.unknown".into(), None);
        };
        let Some(last) = record.last else {
            return (Status::Attention, "drive.backup.none".into(), None);
        };
        let Some(age) = now.checked_sub(last.made) else {
            // The clock was changed, so the age can't be told.
            return (Status::Unknown, "drive.backup.unknown".into(), Some(last));
        };
        let days = age / 86_400;
        let ago = match days {
            0 => "less than a day ago".to_owned(),
            1 => "1 day ago".to_owned(),
            _ => format!("{days} days ago"),
        };
        let (status, id) = if last.intact == Some(false) {
            (Status::Attention, "drive.backup.damaged")
        } else if days > OLD_AFTER_DAYS {
            (Status::Attention, "drive.backup.old")
        } else {
            (Status::Good, "drive.backup.recent")
        };
        (status, TextRef::new(id).with("ago", ago), Some(last))
    }
}

impl Check for LastBackupCheck {
    fn id(&self) -> &str {
        "drive.backup"
    }

    fn module(&self) -> Module {
        Module::Drive
    }

    fn area(&self) -> Area {
        Area::Backups
    }

    fn run(&self) -> Finding {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (status, text, last) = self.look(now);
        let finding = Finding::new(self.id(), self.module(), self.area(), status, text);
        let Some(last) = last else { return finding };
        finding
            .with_evidence(Evidence::private("Backup", last.name))
            .with_evidence(Evidence::new("Files in it", last.files.to_string()))
            .with_evidence(Evidence::new("Left out", last.skipped.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use hu_core::Catalog;

    use super::*;

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 86_400;

    fn status(last: Option<(u64, Option<bool>)>) -> (Status, String) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app/backups.json");
        let last = last.map(|(made, intact)| LastBackup {
            name: "My PC".into(),
            made,
            files: 5,
            skipped: 0,
            intact,
        });
        let record = Record { last, ..Record::default() };
        record.save(&file).unwrap();
        assert_eq!(Record::load(&file).unwrap(), record);
        let (status, text, _) = LastBackupCheck { record: Some(file) }.look(NOW);
        let words = Catalog::load("en").unwrap().words(&text);
        assert!(!words.title.contains('{') && !words.means.contains('{'), "{words:?}");
        (status, words.short.unwrap())
    }

    #[test]
    fn a_backup_is_good_for_a_month() {
        let good = |days: u64| status(Some((NOW - days * DAY, Some(true))));
        assert_eq!(good(0), (Status::Good, "Made less than a day ago".into()));
        assert_eq!(good(1), (Status::Good, "Made 1 day ago".into()));
        assert_eq!(good(30), (Status::Good, "Made 30 days ago".into()));
        assert_eq!(good(31), (Status::Attention, "Made 31 days ago".into()));
        assert_eq!(status(Some((NOW, None))).0, Status::Good);
    }

    #[test]
    fn a_missing_or_damaged_backup_is_never_good() {
        assert_eq!(status(None).0, Status::Attention);
        assert_eq!(status(Some((NOW, Some(false)))).0, Status::Attention);
        // From a clock that was set back.
        assert_eq!(status(Some((NOW + DAY, Some(true)))).0, Status::Unknown);
    }

    #[test]
    fn what_cant_be_read_is_unknown() {
        assert_eq!(LastBackupCheck { record: None }.run().status, Status::Unknown);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("backups.json");
        fs::write(&file, "{ half a rec").unwrap();
        assert_eq!(LastBackupCheck { record: Some(file) }.run().status, Status::Unknown);
    }
}

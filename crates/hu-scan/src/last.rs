//! What stays of a scan after the app closes: enough for the overview, and to
//! go on dealing with what was found.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::Report;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastScan {
    #[serde(with = "time::serde::rfc3339")]
    pub started: OffsetDateTime,
    pub checked: u64,
    pub not_checked: u64,
    pub stopped: bool,
    pub rules_version: String,
    /// Found files that nobody has dealt with yet.
    pub open: Vec<PathBuf>,
}

impl LastScan {
    /// Files whose names aren't valid text can't be written to JSON and are
    /// kept in a readable form, so they may not be recognised later.
    pub fn of(report: &Report) -> Self {
        Self {
            started: report.started,
            checked: report.checked,
            not_checked: report.not_checked_total,
            stopped: report.stopped,
            rules_version: report.rules_version.clone(),
            open: report
                .found
                .iter()
                .filter(|file| !file.probably_mistaken)
                .map(|file| file.path.to_string_lossy().into_owned().into())
                .collect(),
        }
    }

    /// `None` if there was no scan yet.
    pub fn read(file: &Path) -> io::Result<Option<Self>> {
        match std::fs::read(file) {
            Ok(content) => Ok(Some(serde_json::from_slice(&content)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Replaces the file in one step, so a power cut can't leave half of it.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = file.with_extension("new");
        let mut writer = std::fs::File::create(&new)?;
        writer.write_all(&serde_json::to_vec(self)?)?;
        writer.sync_all()?;
        drop(writer);
        std::fs::rename(new, file)
    }

    /// The person moved the file to quarantine or said that it is fine.
    pub fn settle(&mut self, path: &Path) {
        self.open.retain(|open| open != path);
    }

    /// Found files that are still there. One that can't be looked up counts.
    pub fn still_there(&self) -> usize {
        self.open.iter().filter(|path| path.try_exists().unwrap_or(true)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_files_that_are_there_and_not_dealt_with() {
        let temp = tempfile::tempdir().unwrap();
        let [one, two, gone] = ["1", "2", "3"].map(|name| temp.path().join(name));
        std::fs::write(&one, "").unwrap();
        std::fs::write(&two, "").unwrap();
        let mut last = LastScan {
            started: OffsetDateTime::UNIX_EPOCH,
            checked: 3,
            not_checked: 0,
            stopped: false,
            rules_version: "1.0.0".into(),
            open: vec![one.clone(), two, gone],
        };
        assert_eq!(last.still_there(), 2);
        last.settle(&one);
        let file = temp.path().join("new/last.json");
        assert_eq!(LastScan::read(&file).unwrap(), None);
        last.write(&file).unwrap();
        assert_eq!(LastScan::read(&file).unwrap(), Some(last.clone()));
        assert_eq!(last.still_there(), 1);
        std::fs::write(&file, "{").unwrap();
        assert!(LastScan::read(&file).is_err());
    }
}

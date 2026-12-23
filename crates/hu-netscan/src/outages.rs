//! When the internet was gone, so the person can show it to their provider.
//!
//! Windows already watches the connection. This only writes down when its
//! answer changes, while Hüter is open, and sends nothing itself.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::{LookError, os};

/// Half a year.
const KEEP: Duration = Duration::days(180);
/// Without a look for this long, nobody knows what happened in between.
const GAP: Duration = Duration::minutes(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Outage {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub from: OffsetDateTime,
    /// The last moment it was seen to be gone.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub until: OffsetDateTime,
    /// Still going on, as far as anybody knows.
    pub open: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    outages: Vec<Outage>,
}

/// Whether Windows sees the internet.
pub fn online() -> Result<bool, LookError> {
    os::online()
}

impl Log {
    /// A log that can't be read is started again; it is no reason to stop.
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, serde_json::to_vec(self)?)?;
        fs::rename(new, path)
    }

    /// Notes one look. Returns whether the log changed.
    pub fn note(&mut self, online: bool, now: OffsetDateTime) -> bool {
        let before = self.outages.len();
        self.outages.retain(|outage| now - outage.until < KEEP);
        let mut changed = self.outages.len() != before;
        let open = self.outages.last_mut().filter(|outage| outage.open);
        match open {
            Some(outage) if now - outage.until > GAP => {
                outage.open = false;
                changed = true;
                if !online {
                    self.start(now);
                }
            }
            Some(outage) => {
                outage.until = now;
                outage.open = !online;
                changed = true;
            }
            None if !online => {
                self.start(now);
                changed = true;
            }
            None => {}
        }
        changed
    }

    fn start(&mut self, now: OffsetDateTime) {
        self.outages.push(Outage { from: now, until: now, open: true });
    }

    /// Newest first.
    pub fn outages(&self) -> Vec<Outage> {
        self.outages.iter().rev().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_when_it_went_and_came_back() {
        let start = OffsetDateTime::now_utc();
        let at = |minutes: i64| start + Duration::minutes(minutes);
        let mut log = Log::default();
        assert!(!log.note(true, at(0)));
        for minute in 1..=5 {
            assert!(log.note(false, at(minute)));
        }
        assert!(log.note(true, at(6)));
        assert!(!log.note(true, at(7)));
        assert_eq!(log.outages(), [Outage { from: at(1), until: at(6), open: false }]);
    }

    #[test]
    fn time_nobody_watched_is_not_counted() {
        let start = OffsetDateTime::now_utc();
        let at = |minutes: i64| start + Duration::minutes(minutes);
        let mut log = Log::default();
        log.note(false, at(0));
        log.note(false, at(1));
        // The PC was off for the night.
        log.note(false, at(600));
        assert_eq!(
            log.outages(),
            [
                Outage { from: at(600), until: at(600), open: true },
                Outage { from: at(0), until: at(1), open: false },
            ]
        );
        assert!(log.note(true, at(600) + KEEP));
        assert!(log.outages().is_empty());
    }

    #[test]
    fn survives_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("outages.json");
        let mut log = Log::load(&path).unwrap();
        log.note(false, OffsetDateTime::now_utc());
        log.save(&path).unwrap();
        assert_eq!(Log::load(&path).unwrap(), log);
        fs::write(&path, "{").unwrap();
        assert_eq!(Log::load(&path).unwrap(), Log::default());
    }
}

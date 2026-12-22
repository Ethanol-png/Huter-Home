//! Everything the "This PC" screen shows about one drive, and how it changed.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use super::{Drive, Health, Kind, STORAGE, Wear, letter, list};
use crate::list_file::ListFile;
use crate::probe::{DriveEncryption, Hive, Probe, Read};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DriveCard"))]
pub struct Card {
    pub name: String,
    pub kind: Kind,
    pub bytes: u64,
    pub health: Health,
    pub temperature: Option<i16>,
    pub wear: Option<Wear>,
    /// Whether Windows tells the drive which blocks are free, which keeps an
    /// SSD fast. `None` for other drives, or if it can't be read.
    pub trim: Option<bool>,
    pub volumes: Vec<VolumeCard>,
    /// Earlier days, oldest first.
    pub history: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct VolumeCard {
    /// Such as `C:`.
    pub name: String,
    pub bytes: u64,
    pub free: u64,
    /// `None` if Windows doesn't say.
    pub encrypted: Option<bool>,
    /// Whether Windows found damage in the file system that it should repair.
    pub needs_repair: Option<bool>,
}

/// One day of a drive's life.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DriveDay"))]
pub struct Day {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub health: Health,
    pub temperature: Option<i16>,
    /// Percent of its rated life.
    pub used: Option<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    drive: String,
    #[serde(flatten)]
    day: Day,
}

/// A year for four drives.
const KEEP: usize = 4 * 366;
/// A little less than a day, so that it doesn't drift with the time of use.
const APART: Duration = Duration::hours(20);

/// How the drives were on earlier days, kept in one local file.
#[derive(Clone, Debug)]
pub struct History(ListFile<Entry>);

impl History {
    pub fn new(file: PathBuf) -> Self {
        Self(ListFile::new(file, KEEP))
    }

    fn days(&self) -> io::Result<BTreeMap<String, Vec<Day>>> {
        let mut days: BTreeMap<String, Vec<Day>> = BTreeMap::new();
        for Entry { drive, day } in self.0.read()? {
            days.entry(drive).or_default().push(day);
        }
        Ok(days)
    }

    /// Writes down how the drives are today, unless that was already done.
    pub fn record(&self, drives: &[Drive], now: OffsetDateTime) -> io::Result<()> {
        let days = self.days()?;
        for drive in drives {
            let last = days.get(&drive.id).and_then(|days| days.last());
            if last.is_some_and(|last| now - last.at < APART) {
                continue;
            }
            let day = Day {
                at: now,
                health: drive.health,
                temperature: drive.temperature,
                used: drive.wear.as_ref().map(|wear| wear.used),
            };
            self.0.add(Entry { drive: drive.id.clone(), day })?;
        }
        Ok(())
    }

    /// "Forget everything".
    pub fn clear(&self) -> io::Result<()> {
        self.0.clear()
    }
}

/// Reads all drives, and adds what `history` knows about them.
pub fn cards(probe: &dyn Probe, history: Option<&History>) -> Read<Vec<Card>> {
    let trim = trim(probe);
    let repairs = repairs(probe);
    // Without the history the cards are still worth showing.
    let mut days = history.and_then(|history| history.days().ok()).unwrap_or_default();
    Ok(list(probe)?
        .into_iter()
        .map(|drive| Card {
            trim: matches!(drive.kind, Kind::NvmeSsd | Kind::SataSsd).then_some(trim).flatten(),
            volumes: drive
                .volumes
                .iter()
                .map(|volume| VolumeCard {
                    name: format!("{}:", volume.letter),
                    bytes: volume.bytes,
                    free: volume.free,
                    encrypted: encrypted(probe, volume.letter),
                    needs_repair: repairs.get(&volume.letter).copied(),
                })
                .collect(),
            history: days.remove(&drive.id).unwrap_or_default(),
            name: drive.name,
            kind: drive.kind,
            bytes: drive.bytes,
            health: drive.health,
            temperature: drive.temperature,
            wear: drive.wear,
        })
        .collect())
}

fn trim(probe: &dyn Probe) -> Option<bool> {
    let key = r"SYSTEM\CurrentControlSet\Control\FileSystem";
    let off = probe.number(Hive::LocalMachine, key, "DisableDeleteNotification").ok()?;
    Some(off.unwrap_or_default() == 0)
}

fn encrypted(probe: &dyn Probe, letter: char) -> Option<bool> {
    match probe.drive_encryption(letter).ok()? {
        DriveEncryption::On | DriveEncryption::Locked => Some(true),
        // Half-encrypted, or encrypted with the key lying next to it.
        _ => Some(false),
    }
}

fn repairs(probe: &dyn Probe) -> BTreeMap<char, bool> {
    let rows = probe.query(STORAGE, "SELECT DriveLetter, HealthStatus FROM MSFT_Volume");
    rows.unwrap_or_default()
        .iter()
        // 0 is healthy, and every other number is a kind of repair.
        .filter_map(|row| Some((letter(row)?, row.number("HealthStatus")? != 0)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drives::tests::{disk, pc};
    use crate::probe::ReadError;
    use crate::probe::fake::row;

    #[test]
    fn a_card_says_what_windows_knows_and_nothing_else() {
        let key = r"SYSTEM\CurrentControlSet\Control\FileSystem";
        let pc = pc(vec![disk("0", 17, 4, 0), disk("1", 7, 0, 0)], "250000000000");
        let denied = pc.clone().deny(Hive::LocalMachine, key, ReadError::Denied);
        let cards = cards(&denied, None).unwrap();
        assert_eq!(cards[0].trim, None);
        assert_eq!(cards[0].volumes[0].encrypted, None);
        assert_eq!(cards[0].volumes[0].needs_repair, None);

        let volume = row([("DriveLetter", "C".into()), ("HealthStatus", 1u32.into())]);
        let pc = pc
            .set(Hive::LocalMachine, key, "DisableDeleteNotification", 0u32)
            .encrypted('C', DriveEncryption::Suspended)
            .class("MSFT_Volume", Ok(vec![volume]));
        let cards = super::cards(&pc, None).unwrap();
        assert_eq!((cards[0].trim, cards[1].trim), (Some(true), None));
        assert_eq!(cards[0].volumes[0].encrypted, Some(false));
        assert_eq!(cards[0].volumes[0].needs_repair, Some(true));
    }

    #[test]
    fn the_history_gets_one_line_a_day_for_each_drive() {
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path().join("drives.json"));
        let pc = pc(vec![disk("0", 17, 4, 0), disk("1", 11, 3, 1)], "0");
        let start = OffsetDateTime::UNIX_EPOCH;
        for hours in [0, 1, 19, 24, 30, 49] {
            history.record(&list(&pc).unwrap(), start + Duration::hours(hours)).unwrap();
        }
        let cards = cards(&pc, Some(&history)).unwrap();
        let hours = |card: &Card| -> Vec<_> {
            card.history.iter().map(|day| (day.at - start).whole_hours()).collect()
        };
        assert_eq!(hours(&cards[0]), [0, 24, 49]);
        assert_eq!(hours(&cards[1]), [0, 24, 49]);
        assert_eq!(cards[1].history[0].health, Health::Watch);
    }
}

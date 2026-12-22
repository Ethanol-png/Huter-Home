//! The drives in this PC, how full they are and whether they're healthy.

use serde::{Deserialize, Serialize};

use crate::probe::{Probe, Read, ReadError, Row};

pub mod card;
mod checks;
mod wear;

pub use checks::{DriveHealthCheck, FreeSpaceCheck};
pub use wear::Wear;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DriveKind"))]
pub enum Kind {
    NvmeSsd,
    SataSsd,
    HardDisk,
    Usb,
    Other,
}

/// From best to worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DriveHealth"))]
pub enum Health {
    Good,
    /// USB enclosures often hide the drive's own health data.
    NotShared,
    Watch,
    ReplaceSoon,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    pub letter: char,
    pub bytes: u64,
    pub free: u64,
}

impl Volume {
    pub fn free_percent(&self) -> f64 {
        if self.bytes == 0 { 0.0 } else { self.free as f64 / self.bytes as f64 * 100.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub number: u32,
    /// The same for as long as the drive exists. Stays on this PC, because it
    /// can hold the serial number.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub bytes: u64,
    /// The worse of what Windows says and what the drive's own log says.
    pub health: Health,
    /// In degrees Celsius.
    pub temperature: Option<i16>,
    /// The drive's own log. Only NVMe drives show it without administrator
    /// rights.
    pub wear: Option<Wear>,
    pub volumes: Vec<Volume>,
}

const STORAGE: &str = r"ROOT\Microsoft\Windows\Storage";

/// Lists the drives with the volumes that have a letter.
pub fn list(probe: &dyn Probe) -> Read<Vec<Drive>> {
    let disks = probe.query(
        STORAGE,
        "SELECT DeviceId, UniqueId, FriendlyName, MediaType, BusType, Size, HealthStatus \
         FROM MSFT_PhysicalDisk",
    )?;
    let partitions = probe.query(STORAGE, "SELECT DiskNumber, DriveLetter FROM MSFT_Partition")?;
    let volumes = volumes(probe)?;
    let mut drives = disks
        .iter()
        .map(|disk| {
            let number = disk
                .number("DeviceId")
                .and_then(|number| u32::try_from(number).ok())
                .ok_or_else(|| ReadError::Failed("a drive has no number".to_owned()))?;
            let kind = kind(disk);
            let name = disk.text("FriendlyName").unwrap_or_default();
            let wear = (kind == Kind::NvmeSsd).then(|| wear::read(probe, number).ok()).flatten();
            Ok(Drive {
                number,
                id: disk.text("UniqueId").unwrap_or(name).to_owned(),
                name: name.to_owned(),
                kind,
                bytes: size(disk, "Size"),
                health: health(disk, kind).max(wear.as_ref().map_or(Health::Good, Wear::health)),
                temperature: wear::temperature(probe, number).ok().flatten(),
                wear,
                volumes: volumes
                    .iter()
                    .filter(|volume| {
                        partitions.iter().any(|partition| {
                            partition.number("DiskNumber") == Some(number.into())
                                && letter(partition) == Some(volume.letter)
                        })
                    })
                    .cloned()
                    .collect(),
            })
        })
        .collect::<Read<Vec<Drive>>>()?;
    drives.sort_by_key(|drive| drive.number);
    Ok(drives)
}

/// Everything on local drives that has a letter. Card readers without a card
/// have one too, but no size.
pub fn volumes(probe: &dyn Probe) -> Read<Vec<Volume>> {
    let rows = probe.query(
        r"ROOT\CIMV2",
        "SELECT DeviceID, Size, FreeSpace FROM Win32_LogicalDisk \
         WHERE DriveType = 2 OR DriveType = 3",
    )?;
    Ok(rows.iter().filter_map(volume).filter(|volume| volume.bytes > 0).collect())
}

fn kind(disk: &Row) -> Kind {
    // Values from the MSFT_PhysicalDisk documentation.
    match (disk.number("BusType"), disk.number("MediaType")) {
        (Some(7), _) => Kind::Usb,
        (Some(17), _) => Kind::NvmeSsd,
        (_, Some(4)) => Kind::SataSsd,
        (_, Some(3)) => Kind::HardDisk,
        _ => Kind::Other,
    }
}

fn health(disk: &Row, kind: Kind) -> Health {
    match disk.number("HealthStatus") {
        // Windows says "healthy" for a USB drive that tells it nothing.
        Some(0) if kind != Kind::Usb => Health::Good,
        Some(1) => Health::Watch,
        Some(2) => Health::ReplaceSoon,
        _ => Health::NotShared,
    }
}

fn volume(row: &Row) -> Option<Volume> {
    Some(Volume {
        letter: row.text("DeviceID")?.chars().next()?,
        bytes: size(row, "Size"),
        free: size(row, "FreeSpace"),
    })
}

/// The character with the code 0 stands for "no letter".
fn letter(partition: &Row) -> Option<char> {
    partition.text("DriveLetter")?.chars().next().filter(char::is_ascii_alphabetic)
}

fn size(row: &Row, name: &str) -> u64 {
    row.number(name).and_then(|size| u64::try_from(size).ok()).unwrap_or_default()
}

/// Sizes as Windows' own Explorer shows them: 1 GB is 1024³ bytes.
pub fn gigabytes(bytes: u64) -> String {
    let gigabytes = bytes as f64 / f64::from(1 << 30);
    if gigabytes >= 10.0 { format!("{gigabytes:.0} GB") } else { format!("{gigabytes:.1} GB") }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::probe::fake::{Fake, row};

    pub(crate) fn disk(number: &str, bus: u32, media: u32, health: u32) -> Row {
        row([
            ("DeviceId", number.into()),
            ("FriendlyName", format!("Drive {number}").as_str().into()),
            ("MediaType", media.into()),
            ("BusType", bus.into()),
            ("Size", "512110190592".into()),
            ("HealthStatus", health.into()),
        ])
    }

    /// A PC whose only volume, C, is on drive 0.
    pub(crate) fn pc(disks: Vec<Row>, free: &str) -> Fake {
        Fake::default()
            .class("MSFT_PhysicalDisk", Ok(disks))
            .class(
                "MSFT_Partition",
                Ok(vec![
                    row([("DiskNumber", 0u32.into()), ("DriveLetter", "\0".into())]),
                    row([("DiskNumber", 0u32.into()), ("DriveLetter", "C".into())]),
                ]),
            )
            .class(
                "Win32_LogicalDisk",
                Ok(vec![row([
                    ("DeviceID", "C:".into()),
                    ("Size", "500000000000".into()),
                    ("FreeSpace", free.into()),
                ])]),
            )
    }

    #[test]
    fn drives_come_with_their_volumes() {
        let drives =
            list(&pc(vec![disk("1", 7, 0, 0), disk("0", 17, 4, 0)], "250000000000")).unwrap();
        assert_eq!(drives[0].kind, Kind::NvmeSsd);
        assert_eq!(drives[0].health, Health::Good);
        assert_eq!(drives[0].volumes[0].letter, 'C');
        assert_eq!(drives[1].kind, Kind::Usb);
        assert_eq!(drives[1].health, Health::NotShared);
        assert!(drives[1].volumes.is_empty());
    }

    #[test]
    fn the_drives_own_log_can_only_make_it_worse() {
        let health = |windows, used| {
            let log = wear::tests::answer(&[(5, used)]);
            let pc = pc(vec![disk("0", 17, 4, windows)], "0").drive_answer(0, 50, log);
            list(&pc).unwrap()[0].health
        };
        assert_eq!(health(0, 5), Health::Good);
        assert_eq!(health(0, 99), Health::Watch);
        assert_eq!(health(2, 5), Health::ReplaceSoon);
    }
}

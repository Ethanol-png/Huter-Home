//! The drives in this PC, how full they are and whether they're healthy.

use std::sync::Arc;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::Serialize;

use crate::probe::{Probe, Read, ReadError, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    NvmeSsd,
    SataSsd,
    HardDisk,
    Usb,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Health {
    Good,
    /// USB enclosures often hide the drive's own health data.
    NotShared,
    Watch,
    ReplaceSoon,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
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

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drive {
    pub number: u32,
    pub name: String,
    pub kind: Kind,
    pub bytes: u64,
    pub health: Health,
    pub volumes: Vec<Volume>,
}

const STORAGE: &str = r"ROOT\Microsoft\Windows\Storage";

/// Lists the drives with the volumes that have a letter.
pub fn list(probe: &dyn Probe) -> Read<Vec<Drive>> {
    let disks = probe.query(
        STORAGE,
        "SELECT DeviceId, FriendlyName, MediaType, BusType, Size, HealthStatus \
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
            Ok(Drive {
                number,
                name: disk.text("FriendlyName").unwrap_or_default().to_owned(),
                kind,
                bytes: size(disk, "Size"),
                health: health(disk, kind),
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

/// Is any drive wearing out?
pub struct DriveHealthCheck(pub Arc<dyn Probe>);

impl Check for DriveHealthCheck {
    fn id(&self) -> &str {
        "clean.drive-health"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Device
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let drives = match list(&*self.0) {
            Ok(drives) if !drives.is_empty() => drives,
            Ok(_) => return finding(Status::Unknown, "clean.drive-health.unknown".into()),
            Err(error) => {
                return finding(Status::Unknown, "clean.drive-health.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        let worst = drives.iter().max_by_key(|drive| drive.health);
        let (status, text) = match worst {
            Some(drive) if drive.health == Health::ReplaceSoon => (
                Status::Urgent,
                TextRef::new("clean.drive-health.replace").with("drive", &drive.name),
            ),
            Some(drive) if drive.health == Health::Watch => (
                Status::Attention,
                TextRef::new("clean.drive-health.watch").with("drive", &drive.name),
            ),
            // Nothing is known about any of them, so "healthy" would be a guess.
            _ if drives.iter().all(|drive| drive.health == Health::NotShared) => {
                (Status::Unknown, "clean.drive-health.unknown".into())
            }
            _ => (Status::Good, "clean.drive-health.good".into()),
        };
        drives.iter().fold(finding(status, text), |finding, drive| {
            let health = match drive.health {
                Health::Good => "Good",
                Health::NotShared => "This drive doesn't share its health data",
                Health::Watch => "Watch it",
                Health::ReplaceSoon => "Replace soon",
            };
            finding.with_evidence(Evidence::new(drive.name.clone(), health))
        })
    }
}

/// Is a drive nearly full? Windows needs room to update itself.
pub struct FreeSpaceCheck(pub Arc<dyn Probe>);

/// Below these, updates start to fail and an SSD slows down.
const LITTLE_SPACE: (u64, f64) = (20 << 30, 10.0);
const NO_SPACE: (u64, f64) = (5 << 30, 3.0);

fn is_below(volume: &Volume, (bytes, percent): (u64, f64)) -> bool {
    volume.free < bytes && volume.free_percent() < percent
}

impl Check for FreeSpaceCheck {
    fn id(&self) -> &str {
        "clean.free-space"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Device
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        // A volume that spans several drives belongs to none of them, so this
        // starts from the volumes and only leaves out those on USB drives.
        let on_usb: Vec<char> = list(&*self.0)
            .unwrap_or_default()
            .iter()
            .filter(|drive| drive.kind == Kind::Usb)
            .flat_map(|drive| drive.volumes.iter().map(|volume| volume.letter))
            .collect();
        let volumes: Vec<Volume> = match volumes(&*self.0) {
            Ok(volumes) => {
                volumes.into_iter().filter(|volume| !on_usb.contains(&volume.letter)).collect()
            }
            Err(error) => {
                return finding(Status::Unknown, "clean.free-space.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        let Some(fullest) =
            volumes.iter().min_by(|a, b| a.free_percent().total_cmp(&b.free_percent()))
        else {
            return finding(Status::Unknown, "clean.free-space.unknown".into());
        };
        let text = |id: &str, volume: &Volume| {
            TextRef::new(id)
                .with("drive", format!("{}:", volume.letter))
                .with("free", gigabytes(volume.free))
        };
        let full = volumes.iter().find(|volume| is_below(volume, NO_SPACE));
        let tight = volumes.iter().find(|volume| is_below(volume, LITTLE_SPACE));
        let result = match (full, tight) {
            (Some(volume), _) => finding(Status::Urgent, text("clean.free-space.none", volume)),
            (None, Some(volume)) => {
                finding(Status::Attention, text("clean.free-space.low", volume))
            }
            _ => finding(Status::Good, text("clean.free-space.good", fullest)),
        };
        volumes.iter().fold(result, |finding, volume| {
            finding.with_evidence(Evidence::new(
                format!("Drive {}:", volume.letter),
                format!("{} free of {}", gigabytes(volume.free), gigabytes(volume.bytes)),
            ))
        })
    }
}

/// Sizes as Windows' own Explorer shows them: 1 GB is 1024³ bytes.
pub fn gigabytes(bytes: u64) -> String {
    let gigabytes = bytes as f64 / f64::from(1 << 30);
    if gigabytes >= 10.0 { format!("{gigabytes:.0} GB") } else { format!("{gigabytes:.1} GB") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fake::{Fake, row};

    fn disk(number: &str, bus: u32, media: u32, health: u32) -> Row {
        row([
            ("DeviceId", number.into()),
            ("FriendlyName", format!("Drive {number}").as_str().into()),
            ("MediaType", media.into()),
            ("BusType", bus.into()),
            ("Size", "512110190592".into()),
            ("HealthStatus", health.into()),
        ])
    }

    fn pc(disks: Vec<Row>, free: &str) -> Arc<dyn Probe> {
        Arc::new(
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
                ),
        )
    }

    #[test]
    fn drives_come_with_their_volumes() {
        let drives =
            list(&*pc(vec![disk("1", 7, 0, 0), disk("0", 17, 4, 0)], "250000000000")).unwrap();
        assert_eq!(drives[0].kind, Kind::NvmeSsd);
        assert_eq!(drives[0].health, Health::Good);
        assert_eq!(drives[0].volumes[0].letter, 'C');
        assert_eq!(drives[1].kind, Kind::Usb);
        assert_eq!(drives[1].health, Health::NotShared);
        assert!(drives[1].volumes.is_empty());
    }

    #[test]
    fn the_worst_drive_decides() {
        let run = |disks| {
            let finding = DriveHealthCheck(pc(disks, "0")).run();
            (finding.status, finding.text.id)
        };
        assert_eq!(run(vec![disk("0", 17, 4, 0), disk("1", 7, 0, 0)]).0, Status::Good);
        assert_eq!(run(vec![disk("0", 17, 4, 0), disk("1", 11, 3, 1)]).0, Status::Attention);
        assert_eq!(run(vec![disk("0", 17, 4, 1), disk("1", 11, 3, 2)]).0, Status::Urgent);
        assert_eq!(run(vec![disk("0", 7, 0, 0)]).0, Status::Unknown);
        assert_eq!(run(vec![]).0, Status::Unknown);
    }

    #[test]
    fn a_nearly_full_drive_is_noticed() {
        let status = |free| FreeSpaceCheck(pc(vec![disk("0", 17, 4, 0)], free)).run().status;
        assert_eq!(status("250000000000"), Status::Good);
        assert_eq!(status("15000000000"), Status::Attention);
        assert_eq!(status("2000000000"), Status::Urgent);
        assert_eq!(FreeSpaceCheck(Arc::new(Fake::default())).run().status, Status::Unknown);
    }

    #[test]
    fn free_space_counts_volumes_that_span_drives_but_not_usb_drives() {
        let status = |disk| FreeSpaceCheck(pc(vec![disk], "2000000000")).run().status;
        // Windows numbers the drives of a storage pool apart from the pool.
        assert_eq!(status(disk("7", 11, 3, 0)), Status::Urgent);
        assert_eq!(status(disk("0", 7, 0, 0)), Status::Unknown);
    }
}

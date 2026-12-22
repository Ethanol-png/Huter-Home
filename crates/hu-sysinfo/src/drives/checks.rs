//! What the overview says about the drives.

use std::sync::Arc;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};

use super::{Drive, Health, Kind, Volume, gigabytes, list, volumes};
use crate::probe::Probe;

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
            finding.with_evidence(Evidence::new(drive.name.clone(), in_words(drive)))
        })
    }
}

fn in_words(drive: &Drive) -> String {
    let health = match drive.health {
        Health::Good => "Good",
        Health::NotShared => "This drive doesn't share its health data",
        Health::Watch => "Watch it",
        Health::ReplaceSoon => "Replace soon",
    };
    let used = drive.wear.as_ref().map(|wear| format!("{}% of its rated life used", wear.used));
    let temperature = drive.temperature.map(|degrees| format!("{degrees} °C"));
    [Some(health.to_owned()), used, temperature]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drives::tests::{disk, pc};
    use crate::probe::fake::Fake;

    #[test]
    fn the_worst_drive_decides() {
        let run = |disks| {
            let finding = DriveHealthCheck(Arc::new(pc(disks, "0"))).run();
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
        let status =
            |free| FreeSpaceCheck(Arc::new(pc(vec![disk("0", 17, 4, 0)], free))).run().status;
        assert_eq!(status("250000000000"), Status::Good);
        assert_eq!(status("15000000000"), Status::Attention);
        assert_eq!(status("2000000000"), Status::Urgent);
        assert_eq!(FreeSpaceCheck(Arc::new(Fake::default())).run().status, Status::Unknown);
    }

    #[test]
    fn free_space_counts_volumes_that_span_drives_but_not_usb_drives() {
        let status = |disk| FreeSpaceCheck(Arc::new(pc(vec![disk], "2000000000"))).run().status;
        // Windows numbers the drives of a storage pool apart from the pool.
        assert_eq!(status(disk("7", 11, 3, 0)), Status::Urgent);
        assert_eq!(status(disk("0", 7, 0, 0)), Status::Unknown);
    }
}

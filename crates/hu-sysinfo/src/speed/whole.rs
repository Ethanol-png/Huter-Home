//! The whole test: processor, memory, then each drive that may be tested.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::Serialize;
use time::OffsetDateTime;

use super::disk::{self, DiskError};
use super::history::Run;
use super::{Length, Stopped, cpu, memory};
use crate::drives::{Drive, Volume};

/// What is being tested right now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "part", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "SpeedPart"))]
pub enum Part {
    Processor,
    Memory,
    Drive { volume: String },
}

/// A drive without a result, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct NoResult {
    pub volume: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tested {
    pub run: Run,
    pub not_tested: Vec<NoResult>,
}

impl NoResult {
    /// Volumes that belong to none of the drives, such as those of a storage
    /// pool. Whether the drives below them are healthy isn't known.
    pub fn without_a_drive(volumes: &[Volume], drives: &[Drive]) -> Vec<Self> {
        let known = |volume: &&Volume| {
            drives.iter().flat_map(|drive| &drive.volumes).any(|v| v.letter == volume.letter)
        };
        volumes
            .iter()
            .filter(|volume| !known(volume))
            .map(|volume| Self {
                volume: format!("{}:", volume.letter),
                reason: "Hüter can't tell which drive it is on".to_owned(),
            })
            .collect()
    }
}

/// Tests the PC. `own_folder` is where the temporary file goes on its own
/// drive, because Windows doesn't let everyone write to the top of drive C.
/// `on_part` hears what comes next.
pub fn measure(
    drives: &[Drive],
    own_folder: &Path,
    length: &Length,
    stop: &AtomicBool,
    on_part: &dyn Fn(Part),
) -> Result<Tested, Stopped> {
    on_part(Part::Processor);
    let cpu = cpu::measure(length.cpu, stop)?;
    on_part(Part::Memory);
    let memory = memory::measure(length.memory, stop)?;

    let (mut disks, mut not_tested) = (Vec::new(), Vec::new());
    for drive in drives {
        for volume in &drive.volumes {
            let name = format!("{}:", volume.letter);
            let result = match disk::may_test(drive, volume, length) {
                Ok(()) => {
                    on_part(Part::Drive { volume: name.clone() });
                    let folder = folder_on(volume.letter, own_folder);
                    disk::measure(&name, &folder, length, stop)
                }
                Err(reason) => {
                    not_tested.push(NoResult { volume: name, reason: reason.to_string() });
                    continue;
                }
            };
            match result {
                Ok(result) => disks.push(result),
                Err(DiskError::Stopped(stopped)) => return Err(stopped),
                Err(DiskError::Io(error)) => {
                    not_tested.push(NoResult { volume: name, reason: error.to_string() });
                }
            }
        }
    }
    let run = Run { at: OffsetDateTime::now_utc(), cpu, memory, disks };
    Ok(Tested { run, not_tested })
}

fn folder_on(letter: char, own_folder: &Path) -> PathBuf {
    let root = format!("{letter}:\\");
    let own_drive = own_folder.to_string_lossy().to_uppercase();
    if own_drive.starts_with(&root.to_uppercase()) { own_folder.to_owned() } else { root.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drives::{Health, Kind};
    use std::sync::Mutex;
    use std::time::Duration;

    #[test]
    fn a_drive_that_may_not_be_tested_is_named_with_its_reason() {
        let short = Length {
            cpu: Duration::from_millis(30),
            memory: Duration::from_millis(30),
            disk: Duration::from_millis(30),
            disk_file: 1 << 20,
        };
        let drive = |letter, health| Drive {
            number: 0,
            id: String::new(),
            temperature: None,
            wear: None,
            name: "Drive".to_owned(),
            kind: Kind::SataSsd,
            bytes: 100 << 30,
            health,
            volumes: vec![Volume { letter, bytes: 100 << 30, free: 50 << 30 }],
        };
        let drives = [drive('Q', Health::Watch), drive('?', Health::Good)];
        let parts = Mutex::new(Vec::new());
        let folder = tempfile::tempdir().unwrap();
        let tested = measure(&drives, folder.path(), &short, &AtomicBool::new(false), &|part| {
            parts.lock().unwrap().push(part);
        })
        .unwrap();
        assert!(tested.run.cpu.one_core > 0.0 && tested.run.memory.read_gb_per_s > 0.0);
        assert_eq!(
            *parts.lock().unwrap(),
            [Part::Processor, Part::Memory, Part::Drive { volume: "?:".to_owned() }]
        );
        let volumes: Vec<&str> =
            tested.not_tested.iter().map(|drive| drive.volume.as_str()).collect();
        if cfg!(windows) {
            // There can't be a drive "?".
            assert_eq!(volumes, ["Q:", "?:"]);
        } else {
            assert_eq!(volumes[0], "Q:");
        }
        assert!(tested.not_tested[0].reason.contains("healthy"));
    }

    #[test]
    fn a_volume_on_an_unknown_drive_is_named() {
        let volume = |letter| Volume { letter, bytes: 100 << 30, free: 50 << 30 };
        let drive = Drive {
            number: 0,
            id: String::new(),
            temperature: None,
            wear: None,
            name: "Drive".to_owned(),
            kind: Kind::NvmeSsd,
            bytes: 100 << 30,
            health: Health::Good,
            volumes: vec![volume('C')],
        };
        let left_out = NoResult::without_a_drive(&[volume('C'), volume('P')], &[drive]);
        assert_eq!(left_out.len(), 1);
        assert_eq!(left_out[0].volume, "P:");
    }

    #[test]
    fn the_temporary_file_stays_off_the_top_of_the_own_drive() {
        let own = Path::new(r"C:\Users\sam\AppData\Local\hueter");
        assert_eq!(folder_on('c', own), own);
        assert_eq!(folder_on('D', own), Path::new(r"D:\"));
    }
}

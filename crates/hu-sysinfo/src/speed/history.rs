//! Earlier results of this PC, kept in one local file.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::{CpuResult, DiskResult, MemoryResult, median};

/// One complete speed test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub cpu: CpuResult,
    pub memory: MemoryResult,
    pub disks: Vec<DiskResult>,
}

/// Losing more than this against the usual result is worth a finding.
const NOTICEABLE_LOSS: f64 = 20.0;
/// Old results describe an older PC: new Windows, new drivers.
const KEEP: usize = 100;
const COMPARE_WITH: usize = 5;

#[derive(Clone, Debug)]
pub struct History {
    file: PathBuf,
}

impl History {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// Oldest first. No file yet means no results yet.
    pub fn runs(&self) -> io::Result<Vec<Run>> {
        match std::fs::read(&self.file) {
            Ok(content) => Ok(serde_json::from_slice(&content)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    pub fn add(&self, run: &Run) -> io::Result<()> {
        let mut runs = self.runs()?;
        runs.push(run.clone());
        let surplus = runs.len().saturating_sub(KEEP);
        runs.drain(..surplus);
        write_whole(&self.file, &serde_json::to_vec(&runs)?)
    }

    /// "Forget everything".
    pub fn clear(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// Replaces the file in one step, so a power cut can't leave half of it.
fn write_whole(file: &Path, content: &[u8]) -> io::Result<()> {
    let folder = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(folder)?;
    let new = file.with_extension("new");
    let mut writer = std::fs::File::create(&new)?;
    writer.write_all(content)?;
    writer.sync_all()?;
    drop(writer);
    std::fs::rename(new, file)
}

/// One part that got slower.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slower {
    pub part: String,
    /// In percent of the usual speed.
    pub loss: f64,
}

/// Compares the newest run with the median of the five before it.
pub fn slower_parts(runs: &[Run]) -> Vec<Slower> {
    let Some((latest, earlier)) = runs.split_last() else {
        return Vec::new();
    };
    if earlier.is_empty() {
        return Vec::new();
    }
    let earlier = &earlier[earlier.len().saturating_sub(COMPARE_WITH)..];
    let mut slower = Vec::new();
    let mut compare = |part: String, now: f64, before: Vec<f64>| {
        let usual = median(before);
        let loss = if usual > 0.0 { (usual - now) / usual * 100.0 } else { 0.0 };
        if loss > NOTICEABLE_LOSS {
            slower.push(Slower { part, loss });
        }
    };
    let past = |speed: fn(&Run) -> f64| earlier.iter().map(speed).collect();
    compare("Processor".into(), latest.cpu.one_core, past(|run| run.cpu.one_core));
    compare("Processor, all cores".into(), latest.cpu.all_cores, past(|run| run.cpu.all_cores));
    compare("Memory".into(), latest.memory.read_gb_per_s, past(|run| run.memory.read_gb_per_s));
    for disk in &latest.disks {
        let past = |speed: fn(&DiskResult) -> f64| -> Vec<f64> {
            earlier
                .iter()
                .flat_map(|run| &run.disks)
                .filter(|old| old.volume == disk.volume)
                .map(speed)
                .collect()
        };
        let volume = &disk.volume;
        compare(
            format!("Drive {volume} reading"),
            disk.read_mb_per_s,
            past(|disk| disk.read_mb_per_s),
        );
        compare(
            format!("Drive {volume} writing"),
            disk.write_mb_per_s,
            past(|disk| disk.write_mb_per_s),
        );
    }
    slower.sort_by(|a, b| b.loss.total_cmp(&a.loss));
    slower
}

/// Has the PC become slower than it used to be?
pub struct SpeedCheck(pub History);

impl Check for SpeedCheck {
    fn id(&self) -> &str {
        "clean.speed"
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
        let runs = match self.0.runs() {
            Ok(runs) => runs,
            Err(error) => {
                return finding(Status::Unknown, "clean.speed.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        match runs.len() {
            0 => return finding(Status::Info, "clean.speed.never".into()),
            1 => return finding(Status::Info, "clean.speed.first".into()),
            _ => {}
        }
        let slower = slower_parts(&runs);
        let Some(worst) = slower.first() else {
            return finding(Status::Good, "clean.speed.good".into());
        };
        let text = TextRef::new("clean.speed.slower")
            .with("part", &worst.part)
            .with("loss", format!("{:.0}", worst.loss));
        slower.iter().fold(finding(Status::Attention, text), |finding, part| {
            finding.with_evidence(Evidence::new(&part.part, format!("{:.0}% slower", part.loss)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(speed: f64) -> Run {
        Run {
            at: OffsetDateTime::UNIX_EPOCH,
            cpu: CpuResult { one_core: 100.0, all_cores: 800.0, lost_when_hot: 0.0 },
            memory: MemoryResult { read_gb_per_s: 20.0, delay_ns: 80.0 },
            disks: vec![DiskResult {
                volume: "C:".to_owned(),
                read_mb_per_s: speed,
                write_mb_per_s: 2000.0,
                random_reads_per_s: 10_000.0,
                random_writes_per_s: 10_000.0,
            }],
        }
    }

    fn check(speeds: &[f64]) -> Finding {
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path().join("deep/speed.json"));
        for speed in speeds {
            history.add(&run(*speed)).unwrap();
        }
        SpeedCheck(history).run()
    }

    #[test]
    fn a_clear_loss_is_reported_and_a_small_one_is_not() {
        assert_eq!(check(&[]).text.id, "clean.speed.never");
        assert_eq!(check(&[3000.0]).text.id, "clean.speed.first");
        assert_eq!(check(&[3000.0, 2900.0, 2500.0]).status, Status::Good);
        let slow = check(&[3000.0, 2900.0, 3100.0, 1500.0]);
        assert_eq!(slow.status, Status::Attention);
        assert_eq!(slow.text.params["part"], "Drive C: reading");
        assert_eq!(slow.text.params["loss"], "50");
    }

    #[test]
    fn one_odd_result_in_the_past_does_not_count() {
        assert_eq!(check(&[3000.0, 3000.0, 9000.0, 3000.0, 2900.0]).status, Status::Good);
    }

    #[test]
    fn the_history_stays_short_and_can_be_cleared() {
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path().join("speed.json"));
        write_whole(&history.file, &serde_json::to_vec(&vec![run(1.0); KEEP]).unwrap()).unwrap();
        history.add(&run(2.0)).unwrap();
        let runs = history.runs().unwrap();
        assert_eq!(runs.len(), KEEP);
        assert_eq!(runs.last(), Some(&run(2.0)));
        history.clear().unwrap();
        history.clear().unwrap();
        assert!(history.runs().unwrap().is_empty());
    }

    #[test]
    fn a_damaged_history_is_unknown_not_good() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("speed.json");
        std::fs::write(&file, b"[{").unwrap();
        assert_eq!(SpeedCheck(History::new(file)).run().status, Status::Unknown);
    }
}

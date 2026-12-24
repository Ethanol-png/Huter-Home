//! Where the app keeps its own files.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use hu_cleaner::{Guard, HoldingArea, Locations};
use hu_core::UndoRecord;
use hu_sysinfo::drives::card;
use hu_sysinfo::list_file::ListFile;
use hu_sysinfo::speed::history::History;

/// Must match `identifier` in `tauri.conf.json`: the uninstaller offers to
/// delete the folder with this name.
pub const IDENTIFIER: &str = "io.github.ethanol-png.huter-home";

pub const ONLY_ON_WINDOWS: &str = "This only works on Windows so far.";

/// What to say when [`data`] found no folder. On Windows the platform isn't the
/// reason.
pub const NO_FOLDER: &str = if cfg!(windows) {
    "Windows didn't say where Hüter can keep its files, so this can't be done. Restart the PC and try again."
} else {
    ONLY_ON_WINDOWS
};

/// The app's folder on this PC, not synced to other PCs. `None` where Hüter
/// doesn't know the well-known folders, which is everywhere but Windows.
pub fn data() -> Option<PathBuf> {
    Some(Locations::of_this_pc().local_app_data?.join(IDENTIFIER))
}

/// Results of earlier speed tests.
pub fn speed_history() -> Option<History> {
    Some(History::new(data()?.join("speed-tests.json")))
}

/// What the network screen remembers.
pub fn network(file: &str) -> Option<PathBuf> {
    Some(data()?.join("network").join(file))
}

/// The devices of the last look around the home.
pub fn devices() -> Option<PathBuf> {
    network("devices.json")
}

/// How the drives were on earlier days.
pub fn drive_history() -> Option<card::History> {
    Some(card::History::new(data()?.join("drives.json")))
}

/// The list of settings the app changed, with what they were before. Only one
/// change at a time can hold it, so that none gets lost.
pub struct Changes {
    pub list: ListFile<UndoRecord>,
    _turn: MutexGuard<'static, ()>,
}

impl Changes {
    /// Makes a change after writing down how to undo it, so that a crash in
    /// between leaves a way back. A change that fails leaves no trace.
    pub fn make(
        &self,
        record: UndoRecord,
        change: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let id = record.id.clone();
        self.list
            .add(record)
            .map_err(|error| format!("Hüter can't write down how to undo it: {error}"))?;
        change().inspect_err(|_| {
            // The line would only offer to undo what never happened.
            let _ = self.list.read().and_then(|mut records| {
                records.retain(|record| record.id != id);
                self.list.write(&records)
            });
        })
    }
}

/// Two changes can't be made in the same nanosecond.
pub fn new_change_id() -> String {
    format!("{:x}", time::OffsetDateTime::now_utc().unix_timestamp_nanos())
}

pub fn changes() -> Result<Changes, String> {
    static TURN: Mutex<()> = Mutex::new(());
    let folder = data().ok_or(NO_FOLDER)?;
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(Changes { list: ListFile::new(folder.join("changes.json"), 500), _turn: turn })
}

/// What a clean needs to know about this PC.
pub struct Cleaner {
    pub locations: Locations,
    pub guard: Guard,
    pub holding: HoldingArea,
}

impl Cleaner {
    pub fn of_this_pc() -> Result<Self, String> {
        let folder = data().ok_or(NO_FOLDER)?;
        let holding = HoldingArea::open(&folder.join("holding"))
            .map_err(|error| format!("Hüter can't open the place where it keeps files: {error}"))?;
        // Files wait for seven days, not longer.
        holding
            .purge_expired(SystemTime::now())
            .map_err(|error| format!("Hüter can't tidy the place where it keeps files: {error}"))?;
        let locations = Locations::of_this_pc();
        let guard = Guard::new(&locations, &[&folder]);
        Ok(Self { locations, guard, holding })
    }
}

/// Where the scanner keeps its files, and what it brings with it.
pub struct Scanning {
    pub quarantine: PathBuf,
    pub allowed: PathBuf,
    pub last: PathBuf,
}

impl Scanning {
    pub fn of_this_pc() -> Result<Self, String> {
        Ok(Self::below(&data().ok_or(NO_FOLDER)?))
    }

    fn below(folder: &std::path::Path) -> Self {
        Self {
            quarantine: folder.join("quarantine"),
            allowed: folder.join("allowed.txt"),
            last: folder.join("last-scan.json"),
        }
    }
}

/// The threat data that was installed with the app.
pub fn threat_data() -> std::io::Result<PathBuf> {
    let program = std::env::current_exe()?;
    let folder = program.with_file_name("threat-data");
    // `hu-rules build` puts it in `target/bundle` for people who work on Hüter.
    let built = program.parent().and_then(|p| p.parent()).map(|target| target.join("bundle"));
    match built {
        Some(built) if cfg!(debug_assertions) && !folder.exists() => Ok(built),
        _ => Ok(folder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_core::{ActionGroup, Fix, Risk, UndoSupport};

    #[test]
    fn the_way_back_is_written_first_and_a_failed_change_leaves_no_line() {
        static TURN: Mutex<()> = Mutex::new(());
        let folder = tempfile::tempdir().unwrap();
        let list = ListFile::new(folder.path().join("changes.json"), 10);
        let changes = Changes { list, _turn: TURN.lock().unwrap() };
        let record = |id: &str| {
            let fix = Fix::new("fix.x", ActionGroup::Settings, Risk::Low, UndoSupport::Full);
            let nothing = serde_json::Value::Null;
            UndoRecord::new(id, &fix, "x", "clean.done.junk", nothing.clone(), nothing)
        };
        let lines = || changes.list.read().unwrap().len();
        changes
            .make(record("1"), || {
                assert_eq!(lines(), 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(changes.make(record("2"), || Err("no".to_owned())), Err("no".to_owned()));
        assert_eq!(lines(), 1);
    }
}

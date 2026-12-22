//! Where the app keeps its own files.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use hu_cleaner::{Guard, HoldingArea, Locations};
use hu_core::UndoRecord;
use hu_sysinfo::list_file::ListFile;
use hu_sysinfo::speed::history::History;

/// Must match `identifier` in `tauri.conf.json`: the uninstaller offers to
/// delete the folder with this name.
pub const IDENTIFIER: &str = "io.github.ethanol-png.huter-home";

const ONLY_ON_WINDOWS: &str = "This only works on Windows so far.";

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

/// The list of settings the app changed, with what they were before. Only one
/// change at a time can hold it, so that none gets lost.
pub struct Changes {
    pub list: ListFile<UndoRecord>,
    _turn: MutexGuard<'static, ()>,
}

pub fn changes() -> Result<Changes, String> {
    static TURN: Mutex<()> = Mutex::new(());
    let folder = data().ok_or(ONLY_ON_WINDOWS)?;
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
        let folder = data().ok_or(ONLY_ON_WINDOWS)?;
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

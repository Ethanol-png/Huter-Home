//! Where the app keeps its own files.

use std::path::PathBuf;

use hu_cleaner::Locations;
use hu_sysinfo::speed::history::History;

/// Must match `identifier` in `tauri.conf.json`: the uninstaller offers to
/// delete the folder with this name.
pub const IDENTIFIER: &str = "io.github.ethanol-png.huter-home";

/// The app's folder on this PC, not synced to other PCs. `None` where Hüter
/// doesn't know the well-known folders, which is everywhere but Windows.
pub fn data() -> Option<PathBuf> {
    Some(Locations::of_this_pc().local_app_data?.join(IDENTIFIER))
}

/// Results of earlier speed tests.
pub fn speed_history() -> Option<History> {
    Some(History::new(data()?.join("speed-tests.json")))
}

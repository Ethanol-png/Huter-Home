//! The PC speed test. Results stay on this PC.

use hu_sysinfo::drives;
use hu_sysinfo::speed::history::{History, Run, Slower, slower_parts};
use hu_sysinfo::speed::whole::{self, NoResult, Part};
use hu_sysinfo::speed::{Length, Stopped};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::folders;
use crate::jobs::{Jobs, background, send};

#[derive(Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct SpeedView {
    /// Oldest first.
    pub runs: Vec<Run>,
    /// What got slower, comparing the newest run with the ones before it.
    pub slower: Vec<Slower>,
    /// Drives the newest test left out. Only known right after it ran.
    pub not_tested: Vec<NoResult>,
}

fn history() -> Result<History, String> {
    folders::speed_history().ok_or_else(|| "This only works on Windows so far.".to_owned())
}

fn view(history: &History, not_tested: Vec<NoResult>) -> Result<SpeedView, String> {
    let runs =
        history.runs().map_err(|error| format!("Hüter can't read the earlier results: {error}"))?;
    Ok(SpeedView { slower: slower_parts(&runs), runs, not_tested })
}

#[tauri::command]
pub async fn speed_results() -> Result<SpeedView, String> {
    background(|| view(&history()?, Vec::new())).await
}

/// Tests the PC, which takes a minute or two.
#[tauri::command]
pub async fn speed_test(
    progress: Channel<Part>,
    jobs: State<'_, Jobs>,
) -> Result<SpeedView, String> {
    jobs.run(move |stop| {
        let history = history()?;
        // Read them first: a test whose result can't be kept is a waste of time.
        view(&history, Vec::new())?;
        let folder = folders::data().ok_or("This only works on Windows so far.")?;
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("Hüter can't write to its own folder: {error}"))?;
        let probe = hu_sysinfo::probe::this_pc();
        let unseen = |error| format!("Hüter can't see this PC's drives: {error}");
        let drives = drives::list(&*probe).map_err(unseen)?;
        let mut not_tested =
            NoResult::without_a_drive(&drives::volumes(&*probe).map_err(unseen)?, &drives);
        let on_part = |part| send(&progress, part);
        let tested = whole::measure(&drives, &folder, &Length::NORMAL, stop, &on_part)
            .map_err(|Stopped| "The test was stopped, so there is no result.".to_owned())?;
        history
            .add(&tested.run)
            .map_err(|error| format!("The test ran, but its result can't be saved: {error}"))?;
        not_tested.extend(tested.not_tested);
        view(&history, not_tested)
    })
    .await
}

/// Deletes all earlier results.
#[tauri::command]
pub async fn speed_forget() -> Result<SpeedView, String> {
    background(|| {
        let history = history()?;
        history.clear().map_err(|error| format!("Hüter can't delete the results: {error}"))?;
        view(&history, Vec::new())
    })
    .await
}

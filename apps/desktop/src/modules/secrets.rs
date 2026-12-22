//! The secret file finder. It reads, and can open a file's folder.

use std::path::PathBuf;

use hu_cleaner::Locations;
use hu_secrets::{Search, Secret, find};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use super::clean::Shown;
use crate::folders;
use crate::jobs::{Jobs, background, send};

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub struct SecretFile {
    /// Names the file in this search. The screen sends it back, not a path.
    pub id: usize,
    pub path: String,
    pub secret: Secret,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub struct SecretsFound {
    pub files: Vec<SecretFile>,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub total: u64,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub looked_at: u64,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub unreadable_folders: u64,
    pub stopped: bool,
}

/// Looks through the person's own folders. Changes nothing, and saves nothing.
#[tauri::command]
pub async fn secrets_find(
    progress: Channel<u64>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Search>>,
) -> Result<SecretsFound, String> {
    let shown = shown.inner().clone();
    jobs.run(move |stop| {
        if !cfg!(windows) {
            return Err(folders::ONLY_ON_WINDOWS.to_owned());
        }
        let folders: Vec<PathBuf> = Locations::of_this_pc().personal;
        let search = shown.set(find(&folders, stop, &|looked| send(&progress, looked)));
        Ok(SecretsFound {
            files: search
                .found
                .iter()
                .enumerate()
                .map(|(id, found)| SecretFile {
                    id,
                    path: found.path.display().to_string(),
                    secret: found.secret,
                })
                .collect(),
            total: search.found_total,
            looked_at: search.looked_at,
            unreadable_folders: search.unreadable_folders,
            stopped: search.stopped,
        })
    })
    .await
}

/// Opens the folder a found file is in. The file itself isn't opened.
#[tauri::command]
pub async fn secrets_show(id: usize, shown: State<'_, Shown<Search>>) -> Result<(), String> {
    let search = shown.get()?;
    background(move || {
        let folder = search.found.get(id).and_then(|found| found.path.parent());
        let folder = folder.ok_or("Look again first.")?;
        open::that_detached(folder).map_err(|error| format!("Windows didn't open it: {error}"))
    })
    .await
}

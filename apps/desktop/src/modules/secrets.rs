//! The secret file finder: what it found and where that is. It reads, and can
//! open a file's folder.

use std::collections::BTreeMap;
use std::path::PathBuf;

use hu_cleaner::Locations;
use hu_secrets::{Cloud, Encryption, Places, Search, Secret, Service, drive_of, encryption, find};
use hu_sysinfo::probe::Probe;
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
    /// The cloud folder it is in. `None` means none that Hüter knows.
    pub cloud: Option<Cloud>,
    /// Such as `C:`. `None` if the path names no drive.
    pub drive: Option<String>,
    pub encryption: Encryption,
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
    /// Services whose folders couldn't be read, so files in them aren't shown
    /// as theirs.
    pub unread: Vec<Service>,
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
        let locations = Locations::of_this_pc();
        let search = shown.set(find(&locations.personal, stop, &|looked| send(&progress, looked)));
        let probe = hu_sysinfo::probe::this_pc();
        let app_data: Vec<PathBuf> =
            [locations.local_app_data, locations.roaming_app_data].into_iter().flatten().collect();
        Ok(answer(&search, &Places::read(&*probe, &app_data), &*probe))
    })
    .await
}

/// What the screen is told: names and places, never what is in a file.
fn answer(search: &Search, places: &Places, probe: &dyn Probe) -> SecretsFound {
    // Windows is asked once for each drive.
    let mut drives = BTreeMap::new();
    let files = search.found.iter().enumerate().map(|(id, found)| {
        let drive = drive_of(&found.path);
        SecretFile {
            id,
            path: found.path.display().to_string(),
            secret: found.secret,
            cloud: places.cloud_of(&found.path),
            drive: drive.map(|letter| format!("{letter}:")),
            encryption: drive.map_or(Encryption::Unknown, |letter| {
                *drives.entry(letter).or_insert_with(|| encryption(probe, letter))
            }),
        }
    });
    SecretsFound {
        files: files.collect(),
        total: search.found_total,
        looked_at: search.looked_at,
        unreadable_folders: search.unreadable_folders,
        stopped: search.stopped,
        unread: places.unread.clone(),
    }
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use hu_sysinfo::probe::fake::Fake;

    use super::*;

    #[test]
    fn what_is_in_a_file_is_never_in_the_answer() {
        // Made up when the test runs, so that no key is in the source.
        let body = "bm90LWEtcmVhbC1rZXk".repeat(3);
        let key = format!("-----BEGIN {} KEY-----\n{body}\n", "PRIVATE");
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("server.pem"), key).unwrap();
        let search = find(&[temp.path().to_owned()], &AtomicBool::new(false), &|_| {});
        let probe = Fake::default();
        let told = answer(&search, &Places::read(&probe, &[]), &probe);
        assert_eq!(told.files.len(), 1);
        assert_eq!(told.files[0].encryption, Encryption::Unknown);
        let told = serde_json::to_string(&told).unwrap();
        assert!(told.contains("server.pem"));
        assert!(!told.contains(&body) && !told.contains("BEGIN"), "{told}");
    }
}

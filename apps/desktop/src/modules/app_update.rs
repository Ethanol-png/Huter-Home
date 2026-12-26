//! A newer version of Hüter itself, from its releases on GitHub. Looking and
//! installing each happen only when the screen asks, and the screen never names
//! a version, a file or an address: the app keeps what it found.

use std::sync::{Arc, Mutex, PoisonError};

use hu_release::{How, Release, Source, Trouble};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};

use crate::answer::{Answer, Problem, work};
use crate::folders;
use crate::jobs::{Jobs, send};

/// What the last look found.
#[derive(Default)]
pub struct Found(Mutex<Option<Arc<(Source, Release)>>>);

impl Found {
    fn set(&self, found: Option<Arc<(Source, Release)>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = found;
    }

    fn get(&self) -> Option<Arc<(Source, Release)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// A version that is newer than this one.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct NewVersion {
    pub version: String,
    /// The size of the download in bytes.
    pub size: u64,
}

fn problem(trouble: &Trouble) -> Problem {
    let code = match trouble {
        Trouble::NoKey => "no-key",
        Trouble::Stopped => "stopped",
        _ => "failed",
    };
    Problem::from_error(code, trouble)
}

/// Asks GitHub for the newest release. Nothing if this version is it.
#[tauri::command]
pub async fn app_update_check<R: Runtime>(
    app: AppHandle<R>,
    found: State<'_, Found>,
) -> Answer<Option<NewVersion>> {
    let installed = app.package_info().version.clone();
    let newer = work(move || {
        let source = Source::github().map_err(|trouble| problem(&trouble))?;
        let release = source
            .latest(&installed, time::OffsetDateTime::now_utc())
            .map_err(|trouble| problem(&trouble))?;
        Ok(release.map(|release| Arc::new((source, release))))
    })
    .await?;
    let answer = newer
        .as_ref()
        .map(|newer| NewVersion { version: newer.1.version().to_string(), size: newer.1.size() });
    found.set(newer);
    Ok(answer)
}

/// Downloads what the last look found, checks it, starts its installer and
/// closes Hüter so that the installer can replace it. `progress` gets the bytes
/// so far.
#[tauri::command]
pub async fn app_update_install<R: Runtime>(
    app: AppHandle<R>,
    found: State<'_, Found>,
    jobs: State<'_, Jobs>,
    progress: Channel<u64>,
) -> Answer<()> {
    let found =
        found.get().ok_or_else(|| Problem::new("unknown", "Look for a new version first."))?;
    let folder = folders::data()
        .ok_or_else(|| Problem::new("unsupported", folders::NO_FOLDER))?
        .join("updates");
    jobs.run(move |stop| {
        let (source, release) = &*found;
        hu_release::clear(&folder);
        let mut told = 0;
        let ready = source.download(release, &folder, stop, |done, size| {
            // Once per part in a hundred is plenty for a bar.
            if done == size || done - told > size / 100 {
                told = done;
                send(&progress, done);
            }
        });
        ready.and_then(|ready| ready.start(How::Update)).map_err(|trouble| {
            // The words alone cross over; the screen knows it asked to install.
            problem(&trouble).text
        })
    })
    .await
    .map_err(|text| Problem::new("failed", text))?;
    app.exit(0);
    Ok(())
}

/// Stops a download.
#[tauri::command]
pub fn app_update_stop(jobs: State<'_, Jobs>) {
    jobs.stop();
}

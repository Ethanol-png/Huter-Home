//! Commands for the file shredder on the "Drive & backups" screen. The work is
//! done in `hu-shred`.
//!
//! The screen never names a file. It shows a list that was made here from what
//! the person picked in the system's dialog, and sends that list's number back.

use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use hu_shred::{Kind, Preview, Progress, Report, ShredError};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State, ipc::Channel};

use super::drive::{dialog, lock};
use crate::answer::{Answer, Problem, work};

/// More files than this are only counted on the screen.
const SHOWN: usize = 100;

/// The list that is waiting for a yes.
#[derive(Default)]
pub struct Shredder {
    waiting: Mutex<(u32, Option<Preview>)>,
    stop: AtomicBool,
}

impl Shredder {
    /// Keeps a list until it is confirmed. A newer one replaces it.
    pub fn offer(&self, preview: Preview) -> Offer {
        let offer = Offer {
            number: 0,
            files: preview.files.len(),
            bytes: preview.bytes,
            first: preview.files.iter().take(SHOWN).map(|file| file.path.clone()).collect(),
            skipped: preview.skipped.len(),
            first_skipped: preview.skipped.iter().take(SHOWN).cloned().collect(),
            kind: preview.kind,
        };
        let mut waiting = lock(&self.waiting);
        let number = waiting.0.wrapping_add(1);
        *waiting = (number, Some(preview));
        Offer { number, ..offer }
    }

    /// Hands out a list once, and only the one that was shown last.
    fn take(&self, number: u32) -> Answer<Preview> {
        let mut waiting = lock(&self.waiting);
        if waiting.0 != number {
            return Err(gone());
        }
        waiting.1.take().ok_or_else(gone)
    }
}

fn gone() -> Problem {
    Problem::new("no-list", "That list isn't there any more. Pick the files again.")
}

impl From<ShredError> for Problem {
    fn from(err: ShredError) -> Self {
        match err {
            ShredError::Protected(_) => Self::new("protected", format!("{err}.")),
            ShredError::Io(err) => err.into(),
        }
    }
}

/// What would be shredded, for the person to check.
#[derive(Serialize)]
pub struct Offer {
    number: u32,
    files: usize,
    bytes: u64,
    /// The first files. The screen says how many more there are.
    first: Vec<PathBuf>,
    skipped: usize,
    first_skipped: Vec<(PathBuf, String)>,
    kind: Kind,
}

/// Lets the person pick files or a folder, and lists what would be shredded.
/// Changes nothing yet.
#[tauri::command]
pub async fn shred_pick<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    folder: bool,
) -> Answer<Option<Offer>> {
    let dialog = dialog(&window).set_title("Pick what to shred");
    let picked = if folder {
        dialog.pick_folder().await.map(|folder| vec![folder])
    } else {
        dialog.pick_files().await
    };
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        let paths: Vec<PathBuf> = picked.iter().map(|p| p.path().to_path_buf()).collect();
        Ok(Some(app.state::<Shredder>().offer(hu_shred::look(&paths)?)))
    })
    .await
}

/// Overwrites and deletes the files on the list with this number.
#[tauri::command]
pub async fn shred_run<R: Runtime>(
    app: AppHandle<R>,
    number: u32,
    progress: Channel<Progress>,
) -> Answer<Report> {
    work(move || {
        let shredder = app.state::<Shredder>();
        let preview = shredder.take(number)?;
        shredder.stop.store(false, Ordering::Relaxed);
        let mut shown: Option<Instant> = None;
        Ok(hu_shred::shred(&preview, &mut |now| {
            if shown.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
                shown = Some(Instant::now());
                let _ = progress.send(now);
            }
            !shredder.stop.load(Ordering::Relaxed)
        }))
    })
    .await
}

/// Stops shredding. What is gone stays gone.
#[tauri::command]
pub fn shred_stop(shredder: State<'_, Shredder>) {
    shredder.stop.store(true, Ordering::Relaxed);
}

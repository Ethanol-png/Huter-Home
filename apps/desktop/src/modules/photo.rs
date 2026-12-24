//! Commands for the photo cleaner on the "Privacy" screen. The work is done in
//! `hu-photo`.
//!
//! As with the shredder, the screen never names a file. The person picks them
//! in the system's dialog, and the screen sends back the list's number.

use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use hu_photo::{Detail, Preview};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State, ipc::Channel};

use super::drive::{dialog, lock};
use crate::answer::{Answer, Problem, work};

/// The pictures that are waiting for a yes.
#[derive(Default)]
pub struct Photos {
    waiting: Mutex<(u32, Option<Preview>)>,
    stop: AtomicBool,
}

impl Photos {
    /// Keeps a list until it is confirmed. A newer one replaces it.
    pub fn offer(&self, preview: Preview) -> Pictures {
        let files = preview
            .items
            .iter()
            .map(|item| Picture { path: item.path.clone(), found: item.found.clone() })
            .collect();
        let refused = preview.refused.clone();
        let mut waiting = lock(&self.waiting);
        let number = waiting.0.wrapping_add(1);
        *waiting = (number, Some(preview));
        Pictures { number, files, refused }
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
    Problem::new("no-list", "That list isn't there any more. Choose the pictures again.")
}

#[derive(Serialize)]
pub struct Picture {
    path: PathBuf,
    found: BTreeSet<Detail>,
}

/// What was picked, and the kinds of detail in each.
#[derive(Serialize)]
pub struct Pictures {
    number: u32,
    files: Vec<Picture>,
    refused: Vec<(PathBuf, String)>,
}

#[derive(Clone, Serialize)]
pub struct Done {
    done: usize,
    total: usize,
}

#[derive(Serialize)]
pub struct Saved {
    saved: Vec<PathBuf>,
    failed: Vec<(PathBuf, String)>,
    stopped: bool,
}

/// Lets the person pick pictures and says what is in them. Writes nothing.
#[tauri::command]
pub async fn photo_pick<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
) -> Answer<Option<Pictures>> {
    let picked = dialog(&window)
        .set_title("Choose pictures to clean")
        .add_filter("Pictures", &["jpg", "jpeg", "png", "webp", "heic"])
        .add_filter("All files", &["*"])
        .pick_files()
        .await;
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        let paths: Vec<PathBuf> = picked.iter().map(|p| p.path().to_path_buf()).collect();
        Ok(Some(app.state::<Photos>().offer(hu_photo::look(&paths))))
    })
    .await
}

/// Saves cleaned copies of the pictures on the list with this number, beside
/// the originals or in a folder the person picks. `None` if they picked none.
#[tauri::command]
pub async fn photo_clean<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    number: u32,
    elsewhere: bool,
    progress: Channel<Done>,
) -> Answer<Option<Saved>> {
    let folder = if elsewhere {
        let dialog = dialog(&window).set_title("Where to save the copies");
        let Some(folder) = dialog.pick_folder().await else { return Ok(None) };
        Some(folder.path().to_path_buf())
    } else {
        None
    };
    work(move || {
        let photos = app.state::<Photos>();
        let preview = photos.take(number)?;
        photos.stop.store(false, Ordering::Relaxed);
        let report = hu_photo::save_copies(&preview, folder.as_deref(), &mut |now| {
            let _ = progress.send(Done { done: now.done, total: now.total });
            !photos.stop.load(Ordering::Relaxed)
        });
        Ok(Some(Saved { saved: report.saved, failed: report.failed, stopped: report.stopped }))
    })
    .await
}

/// Stops after the picture being written.
#[tauri::command]
pub fn photo_stop(photos: State<'_, Photos>) {
    photos.stop.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_handed_out_once_and_only_the_last_one() {
        let photos = Photos::default();
        let first = photos.offer(Preview::default()).number;
        let second = photos.offer(Preview::default()).number;
        assert!(photos.take(first).is_err());
        assert!(photos.take(second).is_ok());
        assert!(photos.take(second).is_err());
    }
}

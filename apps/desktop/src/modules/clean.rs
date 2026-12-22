//! Junk and browser data: look, choose, move away.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use hu_cleaner::junk::{self, Choice, Group, Line, Preview};
use hu_cleaner::recycle_bin::{self, RecycleBin};
use hu_cleaner::{BatchId, Control, Progress, Skipped, holding, rules};
use hu_core::{Catalog, PlainWords, TextRef};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::folders::Cleaner;
use crate::jobs::{Jobs, background, to_screen};

/// The last thing a screen was shown. The screen names items in it by number,
/// so it can't ask for anything it wasn't shown.
pub struct Shown<T>(Arc<Mutex<Option<Arc<T>>>>);

impl<T> Clone for Shown<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Shown<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T> Shown<T> {
    pub fn set(&self, value: T) -> Arc<T> {
        let value = Arc::new(value);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&value));
        value
    }

    pub fn get(&self) -> Result<Arc<T>, String> {
        let shown = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        shown.ok_or_else(|| "Look for files first.".to_owned())
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct JunkFound {
    pub groups: Vec<JunkGroupView>,
    /// `None` if Windows didn't say.
    pub recycle_bin: Option<RecycleBin>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct JunkGroupView {
    #[serde(flatten)]
    pub group: Group,
    pub words: PlainWords,
}

/// What happened to the files the person chose.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct MovedView {
    pub batch: Option<BatchId>,
    pub files: u64,
    pub bytes: u64,
    pub stopped: bool,
    pub left_alone: u64,
    /// The first of the files that were left alone, with the reasons.
    pub examples: Vec<Skipped>,
}

impl From<holding::Moved> for MovedView {
    fn from(moved: holding::Moved) -> Self {
        let left_alone = moved.skipped.len() as u64;
        let mut examples = moved.skipped;
        examples.truncate(100);
        Self {
            batch: moved.batch,
            files: moved.files,
            bytes: moved.bytes,
            stopped: moved.stopped,
            left_alone,
            examples,
        }
    }
}

/// Looks for junk. Changes nothing.
#[tauri::command]
pub async fn junk_find(
    language: String,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Preview>>,
) -> Result<JunkFound, String> {
    let shown = shown.inner().clone();
    jobs.run(move |stop| {
        let catalog = Catalog::load(&language).map_err(|e| e.to_string())?;
        let Cleaner { locations, guard, .. } = Cleaner::of_this_pc()?;
        // Rules for the whole PC need the Hüter service, which comes later.
        let rules = rules::all(&locations).into_iter().filter(|rule| !rule.needs_admin).collect();
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let preview = shown.set(junk::preview(rules, &guard, &control, SystemTime::now()));
        let words =
            |group: &Group| catalog.words(&TextRef::new(format!("clean.rule.{}", group.rule)));
        Ok(JunkFound {
            groups: preview
                .groups()
                .iter()
                .map(|group| JunkGroupView { words: words(group), group: group.clone() })
                .collect(),
            recycle_bin: recycle_bin::look().ok(),
        })
    })
    .await
}

const PAGE: usize = 100;

/// One page of a group's files, biggest first.
#[tauri::command]
pub async fn junk_files(
    group: String,
    from: usize,
    shown: State<'_, Shown<Preview>>,
) -> Result<Vec<Line>, String> {
    Ok(shown.get()?.page(&group, from, PAGE))
}

/// Moves what the person ticked to the holding area.
#[tauri::command]
pub async fn junk_clean(
    choices: Vec<Choice>,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Preview>>,
) -> Result<MovedView, String> {
    let preview = shown.get()?;
    jobs.run(move |stop| {
        let Cleaner { guard, holding, .. } = Cleaner::of_this_pc()?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let chosen = preview.chosen(&choices);
        junk::apply(&preview, &chosen, &guard, &holding, &control, SystemTime::now())
            .map(|cleaned| cleaned.moved.into())
            .map_err(could_not_hold)
    })
    .await
}

pub fn could_not_hold(error: std::io::Error) -> String {
    format!("Hüter couldn't make a place to keep the files, so nothing was moved: {error}")
}

/// Empties the recycle bin. Windows can't undo this.
#[tauri::command]
pub async fn recycle_bin_empty() -> Result<(), String> {
    background(|| {
        recycle_bin::empty_for_good()
            .map_err(|error| format!("Windows couldn't empty the recycle bin: {error}"))
    })
    .await
}

/// Asks the running job of the Clean screen to stop.
#[tauri::command]
pub fn job_stop(jobs: State<'_, Jobs>) {
    jobs.stop();
}

//! Big files, duplicates and the disk map. These are the person's own files,
//! so nothing is ever ticked for them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::SystemTime;

use hu_cleaner::duplicates::{self, Duplicates, Options, RemoveError};
use hu_cleaner::large::{self, LargeFiles};
use hu_cleaner::map::{self, Detail, Folder};
use hu_cleaner::{Control, Progress, picked};
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::Channel;

use super::clean::{MovedView, Shown, could_not_hold};
use crate::folders::Cleaner;
use crate::jobs::{Jobs, background, to_screen};

/// Somewhere to look. The screen names it by id, never by path.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Place {
    /// `own` for the person's own folders, or a drive such as `C:`.
    pub id: String,
    /// The folders it stands for, for people to read.
    pub folders: Vec<String>,
}

const OWN: &str = "own";

fn places_of(cleaner: &Cleaner) -> BTreeMap<String, Vec<PathBuf>> {
    let mut places = BTreeMap::from([(OWN.to_owned(), cleaner.locations.personal.clone())]);
    let probe = hu_sysinfo::probe::this_pc();
    for volume in hu_sysinfo::drives::list(&*probe).into_iter().flatten().flat_map(|d| d.volumes) {
        let drive = format!("{}:", volume.letter);
        places.insert(drive.clone(), vec![PathBuf::from(format!("{drive}\\"))]);
    }
    places
}

fn folders_of(cleaner: &Cleaner, place: &str) -> Result<Vec<PathBuf>, String> {
    places_of(cleaner).remove(place).ok_or_else(|| format!("There is no drive {place} any more."))
}

/// Where the person can look.
#[tauri::command]
pub async fn places() -> Result<Vec<Place>, String> {
    background(|| {
        let mut places: Vec<Place> = places_of(&Cleaner::of_this_pc()?)
            .into_iter()
            .map(|(id, folders)| Place {
                id,
                folders: folders
                    .iter()
                    .map(|path| hu_cleaner::path_serde::readable(path))
                    .collect(),
            })
            .collect();
        places.sort_by_key(|place| place.id != OWN);
        Ok(places)
    })
    .await
}

/// Finds the 100 biggest files. Changes nothing.
#[tauri::command]
pub async fn large_files_find(
    place: String,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<LargeFiles>>,
) -> Result<LargeFiles, String> {
    let shown = shown.inner().clone();
    jobs.run(move |stop| {
        let cleaner = Cleaner::of_this_pc()?;
        let folders = folders_of(&cleaner, &place)?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let found = large::find(&folders, 100, &cleaner.guard, &control);
        Ok((*shown.set(found)).clone())
    })
    .await
}

/// Moves the ticked files, named by their place in the list.
#[tauri::command]
pub async fn large_files_remove(
    chosen: BTreeSet<usize>,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<LargeFiles>>,
) -> Result<MovedView, String> {
    let shown = shown.get()?;
    jobs.run(move |stop| {
        let Cleaner { guard, holding, .. } = Cleaner::of_this_pc()?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let files: Vec<_> =
            chosen.iter().filter_map(|index| shown.files.get(*index)).cloned().collect();
        picked::hold_large_files(&files, &guard, &holding, &control, SystemTime::now())
            .map(MovedView::from)
            .map_err(could_not_hold)
    })
    .await
}

/// Finds files with the same content. Changes nothing.
#[tauri::command]
pub async fn duplicates_find(
    place: String,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Duplicates>>,
) -> Result<Duplicates, String> {
    let shown = shown.inner().clone();
    jobs.run(move |stop| {
        let cleaner = Cleaner::of_this_pc()?;
        let folders = folders_of(&cleaner, &place)?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let personal = &cleaner.locations.personal;
        let found =
            duplicates::find(&folders, personal, &Options::default(), &cleaner.guard, &control);
        Ok((*shown.set(found)).clone())
    })
    .await
}

/// The copies to move from one set, named by their place in the lists.
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
#[serde(deny_unknown_fields)]
pub struct DuplicateChoice {
    pub set: usize,
    pub copies: BTreeSet<usize>,
}

/// Moves the ticked copies. One copy of each set always stays.
#[tauri::command]
pub async fn duplicates_remove(
    choices: Vec<DuplicateChoice>,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Duplicates>>,
) -> Result<MovedView, String> {
    let shown = shown.get()?;
    jobs.run(move |stop| {
        let Cleaner { guard, holding, .. } = Cleaner::of_this_pc()?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let sets: Vec<_> = choices
            .iter()
            .filter_map(|choice| Some((shown.sets.get(choice.set)?, &choice.copies)))
            .collect();
        duplicates::remove(&sets, &guard, &holding, &control, SystemTime::now())
            .map(MovedView::from)
            .map_err(|error| match error {
                RemoveError::NothingLeft => "At least one copy has to stay.".to_owned(),
                RemoveError::Io(error) => could_not_hold(error),
            })
    })
    .await
}

/// Measures which folders take the space. Changes nothing.
#[tauri::command]
pub async fn disk_map(
    place: String,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
) -> Result<Vec<Folder>, String> {
    jobs.run(move |stop| {
        let folders = folders_of(&Cleaner::of_this_pc()?, &place)?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        Ok(folders.iter().map(|folder| map::measure(folder, Detail::default(), &control)).collect())
    })
    .await
}

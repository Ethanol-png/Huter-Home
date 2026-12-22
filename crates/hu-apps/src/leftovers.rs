//! What an app left behind, and moving it out of the way.
//!
//! A name is weak evidence, so a folder or key only counts if it lies where
//! this app would have put it and no installed app could mean the same place.
//! Nothing is ever ticked for the person: a folder may hold saves or documents
//! made with the app.

use std::path::{Path, PathBuf};

use hu_cleaner::left_behind::{LeftFolder, LeftShortcut};
use hu_cleaner::{Control, Guard, Locations, SkipReason};

use crate::installed::App;
use crate::keys::{self, KeyError};
use crate::names;

/// Something that was found, but stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stays {
    pub what: String,
    pub why: String,
}

#[derive(Debug, Default)]
pub struct Leftovers {
    pub folders: Vec<LeftFolder>,
    pub shortcuts: Vec<LeftShortcut>,
    pub keys: Vec<keys::Before>,
    pub stays: Vec<Stays>,
}

/// A shortcut and what it opens.
#[derive(Clone, Debug)]
pub struct Shortcut {
    pub path: PathBuf,
    pub opens: PathBuf,
}

/// Looks for what `app` left behind. `installed` is the list of apps after it
/// was removed. Changes nothing.
pub fn find(
    app: &App,
    installed: &[App],
    shortcuts: &[Shortcut],
    locations: &Locations,
    guard: &Guard,
    control: &Control<'_>,
) -> Leftovers {
    let others = Others::new(installed);
    let mut found = Leftovers::default();

    for folder in folders(app, locations, &others) {
        match LeftFolder::look(&folder, guard, control) {
            Ok(left) if left.files() == 0 && left.unreadable_folders == 0 => {}
            // The same folder can be reached by two names.
            Ok(left) if found.folders.iter().any(|known| known.path() == left.path()) => {}
            Ok(left) => found.folders.push(left),
            Err(SkipReason::Gone) => {}
            Err(reason) => found.stays.push(Stays {
                what: hu_cleaner::path_serde::readable(&folder),
                why: reason.to_string(),
            }),
        }
    }
    for folder in folders_for_everyone(app, locations, &others) {
        found.stays.push(Stays {
            what: hu_cleaner::path_serde::readable(&folder),
            why: SkipReason::NeedsAdmin.to_string(),
        });
    }
    found.shortcuts = dead_shortcuts(app, shortcuts)
        .filter_map(|shortcut| LeftShortcut::look(&shortcut.path).ok())
        .collect();
    for place in places(app).filter(|place| !others.claim(place)) {
        match keys::read(&place) {
            Ok(key) => found.keys.push(key),
            Err(KeyError::Gone | KeyError::Shared | KeyError::Unsupported) => {}
            Err(error) => found.stays.push(Stays {
                what: format!(r"HKEY_CURRENT_USER\Software\{}", place.join("\\")),
                why: error.to_string(),
            }),
        }
    }
    found
}

fn places(app: &App) -> impl Iterator<Item = Vec<String>> {
    names::places(&app.name, app.publisher.as_deref()).into_iter()
}

/// The places and folders of the apps that are still installed.
struct Others {
    places: Vec<Vec<String>>,
    folders: Vec<PathBuf>,
}

impl Others {
    fn new(installed: &[App]) -> Self {
        Self {
            places: installed.iter().flat_map(places).collect(),
            folders: installed.iter().filter_map(App::home).collect(),
        }
    }

    /// Whether another app could keep something in this place, around it, or
    /// inside it.
    fn claim(&self, place: &[String]) -> bool {
        self.places
            .iter()
            .any(|other| other.iter().zip(place).all(|(a, b)| a.to_lowercase() == b.to_lowercase()))
    }

    fn claim_folder(&self, folder: &Path) -> bool {
        self.folders.iter().any(|other| is_within(other, folder) || is_within(folder, other))
    }
}

/// Folders of this app in the user's app data that may exist.
fn folders(app: &App, locations: &Locations, others: &Others) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for base in locations.app_data() {
        for place in places(app).filter(|place| !others.claim(place)) {
            folders.push(base.join(place.iter().collect::<PathBuf>()));
            if Some(&base) == locations.local_app_data.as_ref() {
                folders.push(base.join("Programs").join(place.iter().collect::<PathBuf>()));
            }
        }
        // The folder the app itself named, whatever it is called.
        if let Some(below) = app.folder.as_deref().and_then(|folder| below(folder, &base)) {
            let place: Vec<String> =
                below.iter().skip_while(|name| name.as_str() == "Programs").cloned().collect();
            if !place.is_empty() && !others.claim(&place) {
                folders.extend(app.folder.clone());
            }
        }
    }
    folders.retain(|folder| !others.claim_folder(folder));
    folders.dedup();
    folders
}

/// The same for folders that need an administrator. They are only named.
fn folders_for_everyone(app: &App, locations: &Locations, others: &Others) -> Vec<PathBuf> {
    let bases = locations.program_files.iter().chain(&locations.program_data);
    let mut folders: Vec<PathBuf> = bases
        .flat_map(|base| {
            places(app)
                .filter(|place| !others.claim(place))
                .map(|place| base.join(place.iter().collect::<PathBuf>()))
        })
        .chain(app.folder.clone().filter(|folder| {
            locations.program_files.iter().any(|base| folder != base && is_within(folder, base))
        }))
        .filter(|folder| !others.claim_folder(folder) && folder.is_dir())
        .collect();
    folders.sort();
    folders.dedup();
    folders
}

/// Shortcuts to a program of this app that is gone.
fn dead_shortcuts<'a>(app: &App, shortcuts: &'a [Shortcut]) -> impl Iterator<Item = &'a Shortcut> {
    let home = app.home();
    shortcuts.iter().filter(move |shortcut| {
        home.as_deref().is_some_and(|home| {
            home.components().count() > 2
                && is_within(&shortcut.opens, home)
                && !shortcut.opens.exists()
        })
    })
}

/// The shortcuts in this user's Start menu and on their desktop.
pub fn shortcuts() -> Vec<Shortcut> {
    #[cfg(windows)]
    return crate::windows::shortcuts();
    #[cfg(not(windows))]
    Vec::new()
}

fn is_within(path: &Path, folder: &Path) -> bool {
    below(path, folder).is_some()
}

/// The names between `folder` and `path`, ignoring case as Windows does.
fn below(path: &Path, folder: &Path) -> Option<Vec<String>> {
    let names = |path: &Path| -> Vec<String> {
        path.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect()
    };
    let (path, folder) = (names(path), names(folder));
    let starts = path.len() >= folder.len()
        && folder.iter().zip(&path).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
    starts.then(|| path[folder.len()..].to_vec())
}

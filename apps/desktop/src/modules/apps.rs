//! Installed apps: starting their uninstallers and clearing up after them.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use hu_apps::installed::{self, App};
use hu_apps::leftovers::{self, Leftovers, Stays};
use hu_apps::{keys, uninstall, unused};
use hu_cleaner::{Control, Locations, Progress, left_behind, path_serde};
use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoRecord, UndoSupport};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use super::clean::{MovedView, Shown, could_not_hold};
use crate::folders::{self, Cleaner};
use crate::jobs::{Jobs, background, to_screen};

/// The app whose uninstaller was started last, as it was listed before. Its
/// entry is gone once it is removed, and with it the only hint to its folders.
#[derive(Default)]
pub struct Removing(Mutex<Option<App>>);

impl Removing {
    fn set(&self, app: App) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(app);
    }

    fn get(&self) -> Result<App, String> {
        let app = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        app.ok_or_else(|| "Remove an app first.".to_owned())
    }
}

fn installed() -> Result<Vec<App>, String> {
    installed::list(&*hu_sysinfo::probe::this_pc())
        .map_err(|error| format!("Hüter can't read Windows' list of apps: {error}"))
}

/// The apps Windows lists, by name.
#[tauri::command]
pub async fn apps_installed() -> Result<Vec<App>, String> {
    background(installed).await
}

/// Program folders that nothing seems to use. Only looks, and nothing here can
/// remove one.
#[tauri::command]
pub async fn apps_unused() -> Result<unused::Search, String> {
    background(|| {
        let installed = installed()?;
        let locations = Locations::of_this_pc();
        let probe = hu_sysinfo::probe::this_pc();
        let mut references = unused::references(&*probe, &installed, &locations);
        unused::add_shortcuts_and_tasks(&mut references, &locations);
        Ok(unused::find(
            &installed,
            &references,
            &locations,
            &unused::maker,
            &Control::unattended(),
            SystemTime::now(),
        ))
    })
    .await
}

/// Starts an app's own uninstaller and returns right away.
#[tauri::command]
pub async fn app_uninstall(id: String, removing: State<'_, Removing>) -> Result<(), String> {
    let app = background(move || {
        let app = installed()?.into_iter().find(|app| app.id == id);
        let app = app.ok_or("This app isn't installed any more.")?;
        uninstall::start(&app).map_err(|error| format!("Nothing was removed: {error}."))?;
        Ok(app)
    })
    .await?;
    removing.set(app);
    Ok(())
}

/// Whether Windows still lists the app whose uninstaller was started.
#[tauri::command]
pub async fn app_is_installed(removing: State<'_, Removing>) -> Result<bool, String> {
    let app = removing.get()?;
    background(move || Ok(installed()?.iter().any(|other| other.id == app.id))).await
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub enum LeftoverKind {
    Folder,
    Shortcut,
    Key,
}

/// Something the app left behind. The screen names it by its place in the list.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Leftover {
    pub kind: LeftoverKind,
    pub path: String,
    /// Files in a folder, or entries in a registry key.
    pub items: u64,
    pub bytes: u64,
}

/// Something that was found but has to stay, and why.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct LeftoverStays {
    pub path: String,
    pub reason: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct LeftoversFound {
    pub app: String,
    pub items: Vec<Leftover>,
    pub stays: Vec<LeftoverStays>,
}

fn view(app: &App, found: &Leftovers) -> LeftoversFound {
    let folders = found.folders.iter().map(|left| Leftover {
        kind: LeftoverKind::Folder,
        path: path_serde::readable(left.path()),
        items: left.files(),
        bytes: left.bytes,
    });
    let shortcuts = found.shortcuts.iter().map(|left| Leftover {
        kind: LeftoverKind::Shortcut,
        path: path_serde::readable(left.path()),
        items: 1,
        bytes: 0,
    });
    let keys = found.keys.iter().map(|left| Leftover {
        kind: LeftoverKind::Key,
        path: format!(r"HKEY_CURRENT_USER\{}", left.path()),
        items: left.tree().count() as u64,
        bytes: 0,
    });
    LeftoversFound {
        app: app.name.clone(),
        items: folders.chain(shortcuts).chain(keys).collect(),
        stays: found
            .stays
            .iter()
            .map(|Stays { what, why }| LeftoverStays { path: what.clone(), reason: why.clone() })
            .collect(),
    }
}

/// Looks for what the removed app left behind. Changes nothing.
#[tauri::command]
pub async fn app_leftovers(
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    removing: State<'_, Removing>,
    shown: State<'_, Shown<Leftovers>>,
) -> Result<LeftoversFound, String> {
    let app = removing.get()?;
    let shown = shown.inner().clone();
    jobs.run(move |stop| {
        let Cleaner { locations, guard, .. } = Cleaner::of_this_pc()?;
        let installed = installed()?;
        if installed.iter().any(|other| other.id == app.id) {
            return Err(format!("{} is still installed.", app.name));
        }
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        let shortcuts = leftovers::shortcuts();
        let found = leftovers::find(&app, &installed, &shortcuts, &locations, &guard, &control);
        Ok(view(&app, &shown.set(found)))
    })
    .await
}

/// What happened to the leftovers the person ticked.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct LeftoversMoved {
    pub files: MovedView,
    /// Registry keys that were removed. Each has its own line in the undo history.
    pub keys: u64,
    pub keys_left: Vec<LeftoverStays>,
}

/// Names the change in the undo list, so that `change_undo` knows how to take
/// it back.
pub const REMOVE_KEY: &str = "fix.app.remove-key";

/// Moves the ticked folders and shortcuts to the holding area, and removes the
/// ticked registry keys after writing down what was in them.
#[tauri::command]
pub async fn app_leftovers_remove(
    chosen: BTreeSet<usize>,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    removing: State<'_, Removing>,
    shown: State<'_, Shown<Leftovers>>,
) -> Result<LeftoversMoved, String> {
    let shown = shown.get()?;
    let app = removing.get()?;
    jobs.run(move |stop| {
        let Cleaner { guard, holding, .. } = Cleaner::of_this_pc()?;
        let report = to_screen(progress);
        let control = Control::new(stop, &report);
        // The numbers count folders first, then shortcuts, then keys, as `view` does.
        let mut number = 0..;
        let mut is_chosen = || number.next().is_some_and(|number| chosen.contains(&number));
        let folders: Vec<_> = shown.folders.iter().filter(|_| is_chosen()).collect();
        let shortcuts: Vec<_> = shown.shortcuts.iter().filter(|_| is_chosen()).collect();
        let keys: Vec<_> = shown.keys.iter().filter(|_| is_chosen()).collect();

        let now = SystemTime::now();
        let files = left_behind::hold(&folders, &shortcuts, &guard, &holding, &control, now)
            .map_err(could_not_hold)?;
        let mut moved = LeftoversMoved { files: files.into(), keys: 0, keys_left: Vec::new() };
        for key in keys {
            match remove_key(&app, key) {
                Ok(()) => moved.keys += 1,
                Err(reason) => moved.keys_left.push(LeftoverStays {
                    path: format!(r"HKEY_CURRENT_USER\{}", key.path()),
                    reason,
                }),
            }
        }
        Ok(moved)
    })
    .await
}

fn remove_key(app: &App, key: &keys::Before) -> Result<(), String> {
    let fix = Fix::new(REMOVE_KEY, ActionGroup::Cleanup, Risk::Low, UndoSupport::Full);
    let record = UndoRecord::new(
        folders::new_change_id(),
        &fix,
        "clean.apps",
        TextRef::new("clean.done.app-key").with("app", &app.name).with("key", key.path()),
        serde_json::to_value(key).map_err(|error| error.to_string())?,
        serde_json::Value::Null,
    );
    folders::changes()?.make(record, || keys::remove(key).map_err(|error| error.to_string()))
}

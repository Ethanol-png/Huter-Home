//! Watching: a look at the PC every minute while Hüter is open, the list of
//! what happened, and the few pop-ups. It only reads.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use hu_cleaner::Locations;
use hu_core::{Catalog, Finding, TextRef, run_checks};
use hu_fix::Look as _;
use hu_ipc::Client;
use hu_scan::Scanner;
use hu_scan::allow::AllowList;
use hu_scan::bundle::Bundle;
use hu_scan::pool::WorkerSetup;
use hu_watch::downloads::Downloads;
use hu_watch::service::{Attempt, FailedSignIns};
use hu_watch::settings::is_watched;
use hu_watch::{Event, Journal, Judge, Level, Memory, Watcher, look, signature};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager, Runtime, State};
use tauri_plugin_notification::NotificationExt as _;
use time::OffsetDateTime;

use crate::folders::{self, Scanning, threat_data};
use crate::jobs::background;
use crate::{autostart, fixes};

/// How often to look. A look asks Windows a few questions and takes well under
/// a second.
const PAUSE: Duration = Duration::from_secs(60);
/// How many events the screen lists.
const SHOWN: usize = 200;

/// The watcher, shared by the loop and the screen. `None` outside Windows.
#[derive(Clone, Default)]
pub struct Watch(Arc<Mutex<Option<Watcher>>>);

struct Files {
    memory: PathBuf,
    events: Journal,
    off: PathBuf,
}

impl Files {
    fn of_this_pc() -> Option<Self> {
        let folder = folders::data()?;
        Some(Self {
            memory: folder.join("watch.json"),
            events: Journal::new(folder.join("events.jsonl")),
            off: folder.join("watch-off"),
        })
    }

    /// A missing or broken memory starts over: what is there now is normal.
    fn memory(&self) -> Memory {
        let content = fs::read(&self.memory).unwrap_or_default();
        serde_json::from_slice(&content).unwrap_or_default()
    }

    fn save(&self, memory: &Memory) -> io::Result<()> {
        if let Some(folder) = self.memory.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = self.memory.with_extension("new");
        fs::write(&new, serde_json::to_vec(memory)?)?;
        fs::rename(new, &self.memory)
    }
}

/// Starts looking. Returns at once; the work goes on in its own thread.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    let Some(files) = Files::of_this_pc() else { return };
    let watch = app.state::<Watch>().inner().clone();
    *watch.lock() = Some(Watcher::new(files.memory()));
    let spawned = std::thread::Builder::new()
        .name("watch".to_owned())
        .spawn(move || watch_forever(&app, &watch, &files));
    if let Err(error) = spawned {
        eprintln!("Hüter can't watch: {error}");
    }
}

impl Watch {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Watcher>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Deletes the timeline and what the watcher remembers, in `data`. The
    /// watcher writes its memory every minute, so it starts over too, under the
    /// same lock. What is on the PC at its next look is normal again.
    pub(super) fn forget(&self, data: &std::path::Path) -> Result<(), String> {
        let mut watcher = self.lock();
        let timeline = super::own_data::remove(&[data.join("events.jsonl")]);
        let memory = super::own_data::remove(&[data.join("watch.json")]);
        if memory.is_ok()
            && let Some(watcher) = watcher.as_mut()
        {
            *watcher = Watcher::new(Memory::default());
        }
        timeline.and(memory)
    }
}

fn watch_forever<R: Runtime>(app: &AppHandle<R>, watch: &Watch, files: &Files) {
    let probe = hu_sysinfo::probe::this_pc();
    let downloads = Locations::of_this_pc().personal.into_iter().find(|folder| {
        folder.file_name().is_some_and(|name| name.eq_ignore_ascii_case("Downloads"))
    });
    // Only what arrives from now on: older files are for a scan.
    let mut downloads = downloads.map(|folder| Downloads::new(folder, SystemTime::now()));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let judge = Judge { is_file: &|path| path.is_file(), signature: &signature::check, cores };
    loop {
        if files.off.exists() {
            std::thread::sleep(PAUSE);
            continue;
        }
        // Looking takes a moment, so the screen isn't kept waiting for it.
        let mut seen = look(&*probe, hu_sysinfo::startup::list_this_pc);
        // Only an administrator may read that log, so the service reads it.
        // Without the service it stays unread.
        if seen.failed_sign_ins.is_err()
            && let Ok(attempts) =
                Client.look::<Vec<Attempt>>(FailedSignIns::NAME, serde_json::Value::Null)
        {
            seen.failed_sign_ins = Ok(attempts.iter().filter_map(Attempt::sign_in).collect());
        }
        let harmful = downloads.as_mut().map(harmful_downloads).unwrap_or_default();
        let now = OffsetDateTime::now_utc();
        let (due, confirming) = watch.lock().as_ref().map_or((false, false), |watcher| {
            (watcher.settings_due(now), watcher.settings_unconfirmed())
        });
        let protections = due.then(|| protections(&probe));
        // The history says what the person switched off in Hüter themselves. It
        // is only needed to confirm a change. What can't be read is left out.
        let history = if confirming { fixes::history().0 } else { Vec::new() };
        let mut events = Vec::new();
        // The list is written while the lock is held: the network screen's
        // watcher adds to it too.
        let mut watcher = watch.lock();
        if let Some(watcher) = watcher.as_mut() {
            watcher.set_quiet(quiet_now());
            for name in harmful {
                let text = TextRef::new("watch.download.harmful").with("file", &name);
                events.extend(watcher.event(format!("download:{name}"), Level::Urgent, text, now));
            }
            events.extend(watcher.compare(&seen, &judge, now));
            if let Some(protections) = &protections {
                let version = env!("CARGO_PKG_VERSION");
                events.extend(watcher.settings(protections, &history, version, now));
            }
            if let Err(error) = files.save(&watcher.memory) {
                eprintln!("Hüter can't save what it watched: {error}");
            }
        }
        if let Err(error) = files.events.add(&events) {
            eprintln!("Hüter can't save the timeline: {error}");
        }
        drop(watcher);
        pop_up(app, &events);
        offer_stick_scans(app, &events);
        std::thread::sleep(PAUSE);
    }
}

/// Whether pop-ups would be in the way. If Windows doesn't say, they aren't.
fn quiet_now() -> bool {
    matches!(hu_sysinfo::quiet::busy(), Ok(Some(_)))
}

/// The watched checks, and no others: some of the rest take long or ask
/// servers.
fn protections(probe: &Arc<dyn hu_sysinfo::Probe>) -> Vec<Finding> {
    let mut checks = hu_checkup::checks(probe, None);
    checks.retain(|check| is_watched(check.id()));
    run_checks(&checks)
}

/// Takes something another part of the app noticed into the timeline, with the
/// same daily limit on pop-ups. Does nothing while watching is switched off.
pub(crate) fn report<R: Runtime>(app: &AppHandle<R>, about: String, level: Level, text: TextRef) {
    let Some(files) = Files::of_this_pc() else { return };
    if files.off.exists() {
        return;
    }
    let watch = app.state::<Watch>().inner().clone();
    let mut watcher = watch.lock();
    let Some(watcher_now) = watcher.as_mut() else { return };
    watcher_now.set_quiet(quiet_now());
    let events: Vec<Event> =
        watcher_now.event(about, level, text, OffsetDateTime::now_utc()).into_iter().collect();
    if let Err(error) = files.save(&watcher_now.memory) {
        eprintln!("Hüter can't save what it watched: {error}");
    }
    if let Err(error) = files.events.add(&events) {
        eprintln!("Hüter can't save the timeline: {error}");
    }
    drop(watcher);
    pop_up(app, &events);
}

/// The names of new downloads that a scan finds harmful. If the scanner can't
/// run, there is nothing to say: the next scan the person starts tells them why.
fn harmful_downloads(downloads: &mut Downloads) -> Vec<String> {
    let new = downloads.look().unwrap_or_default();
    if new.is_empty() {
        return Vec::new();
    }
    let scanner = || {
        let bundle = Bundle::open_shipped(&threat_data().ok()?).ok()?;
        let allowed = AllowList::open(&Scanning::of_this_pc().ok()?.allowed).ok()?;
        Some(Scanner::new(WorkerSetup::beside_this_program().ok()?, bundle, allowed))
    };
    let Some(scanner) = scanner() else { return Vec::new() };
    let stop = std::sync::atomic::AtomicBool::new(false);
    let Ok(report) = scanner.scan(&new, &stop, &|_| {}) else { return Vec::new() };
    report
        .found
        .iter()
        .filter(|file| !file.probably_mistaken)
        .filter_map(|file| Some(file.path.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

/// A USB drive that is new to this PC, for the screen to offer a scan of.
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub struct StickOffer {
    pub about: String,
    pub title: String,
}

/// The new sticks the person didn't ask to hear no more of. Muted ones are only
/// written down, so their level says so.
fn stick_offers(events: &[Event]) -> impl Iterator<Item = &Event> {
    events.iter().filter(|event| event.text.id == "watch.stick.new" && event.level != Level::Record)
}

/// Tells the screen, which only offers: a scan starts when the person clicks.
fn offer_stick_scans<R: Runtime>(app: &AppHandle<R>, events: &[Event]) {
    let Ok(catalog) = Catalog::load("en") else { return };
    for event in stick_offers(events) {
        let title = catalog.words(&event.text).title;
        let _ = app.emit("stick-arrived", StickOffer { about: event.about.clone(), title });
    }
}

fn pop_up<R: Runtime>(app: &AppHandle<R>, events: &[Event]) {
    let Ok(catalog) = Catalog::load("en") else { return };
    for event in events.iter().filter(|event| event.pop_up) {
        let words = catalog.words(&event.text);
        // The app's timeline has it even if Windows shows nothing.
        let _ = app.notification().builder().title(words.title).body(words.means).show();
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub struct WatchView {
    /// False if the person switched watching off.
    pub on: bool,
    /// Whether Windows starts Hüter at sign-in. `None` if that can't be read.
    pub start_with_windows: Option<bool>,
    /// Newest first.
    pub events: Vec<EventView>,
    /// How many things the person said not to be told about.
    pub muted: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub struct EventView {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub about: String,
    pub level: Level,
    /// The kind of event, such as `watch.camera.new`.
    pub kind: String,
    pub title: String,
    pub means: String,
}

/// The timeline.
#[tauri::command]
pub async fn watch_view(watch: State<'_, Watch>) -> Result<WatchView, String> {
    let watch = watch.inner().clone();
    background(move || view(&watch)).await
}

/// Switches watching on or off.
#[tauri::command]
pub async fn watch_switch(on: bool, watch: State<'_, Watch>) -> Result<WatchView, String> {
    let watch = watch.inner().clone();
    background(move || {
        let files = files()?;
        let done = if on {
            match fs::remove_file(&files.off) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        } else {
            fs::create_dir_all(files.off.parent().unwrap_or(&files.off))
                .and_then(|()| fs::write(&files.off, ""))
        };
        done.map_err(|error| format!("Hüter can't save that: {error}."))?;
        view(&watch)
    })
    .await
}

/// Starts Hüter with Windows, or stops doing that. Undo puts it back.
#[tauri::command]
pub async fn watch_start_with_windows<R: Runtime>(
    on: bool,
    app: AppHandle<R>,
    watch: State<'_, Watch>,
) -> Result<WatchView, String> {
    let watch = watch.inner().clone();
    background(move || {
        fixes::apply(autostart::NAME, &serde_json::json!({ "on": on }), "", &|_| ())
            .map_err(|problem| format!("Hüter can't change that: {problem}."))?;
        set_icon(&app, on);
        view(&watch)
    })
    .await
}

/// The icon by the clock goes with the switch.
fn set_icon<R: Runtime>(app: &AppHandle<R>, on: bool) {
    #[cfg(windows)]
    if on {
        // Without the icon, closing the window still closes Hüter.
        if let Err(error) = crate::tray::show(app) {
            eprintln!("Hüter can't show its icon: {error}");
        }
    } else {
        crate::tray::remove(app);
    }
    #[cfg(not(windows))]
    let _ = (app, on);
}

/// "Don't tell me about this again", or, without `about`, forget all of those.
#[tauri::command]
pub async fn watch_mute(
    about: Option<String>,
    watch: State<'_, Watch>,
) -> Result<WatchView, String> {
    let watch = watch.inner().clone();
    background(move || {
        let files = files()?;
        if let Some(watcher) = watch.lock().as_mut() {
            match about {
                Some(about) => watcher.mute(&about),
                None => watcher.unmute_all(),
            }
            files.save(&watcher.memory).map_err(|error| format!("Hüter can't save: {error}."))?;
        }
        view(&watch)
    })
    .await
}

/// Empties the timeline.
#[tauri::command]
pub async fn watch_forget(watch: State<'_, Watch>) -> Result<WatchView, String> {
    let watch = watch.inner().clone();
    background(move || {
        let files = files()?;
        files.events.clear().map_err(|error| format!("Hüter can't empty it: {error}."))?;
        if let Some(watcher) = watch.lock().as_mut() {
            watcher.forget_settings();
            files.save(&watcher.memory).map_err(|error| format!("Hüter can't save: {error}."))?;
        }
        view(&watch)
    })
    .await
}

/// Whether the person left watching on. `None` if that can't be told.
pub(super) fn switched_on() -> Option<bool> {
    Files::of_this_pc()?.off.try_exists().ok().map(|off| !off)
}

fn files() -> Result<Files, String> {
    Files::of_this_pc().ok_or_else(|| folders::NO_FOLDER.to_owned())
}

fn view(watch: &Watch) -> Result<WatchView, String> {
    let files = files()?;
    let catalog = Catalog::load("en").map_err(|error| error.to_string())?;
    let events = files.events.read().map_err(|error| format!("Hüter can't read it: {error}."))?;
    let muted = watch.lock().as_ref().map_or(0, Watcher::muted);
    Ok(WatchView {
        on: !files.off.exists(),
        start_with_windows: autostart::is_switched_on(&*hu_settings::this_pc()),
        muted,
        events: events
            .into_iter()
            .rev()
            .take(SHOWN)
            .map(|event| {
                let words = catalog.words(&event.text);
                EventView {
                    at: event.at,
                    about: event.about,
                    level: event.level,
                    kind: event.text.id,
                    title: words.title,
                    means: words.means,
                }
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_stick_that_was_muted_is_not_offered() {
        let mut watcher = Watcher::new(Memory::default());
        watcher.mute("stick:2");
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut events = Vec::new();
        for about in ["stick:1", "stick:2"] {
            let text = TextRef::new("watch.stick.new");
            events.extend(watcher.event(about.to_owned(), Level::Notice, text, now));
        }
        let offered: Vec<&str> = stick_offers(&events).map(|e| e.about.as_str()).collect();
        assert_eq!(offered, ["stick:1"]);
    }

    #[test]
    fn forgetting_starts_the_running_watcher_over() {
        let data = tempfile::tempdir().unwrap();
        for name in ["events.jsonl", "watch.json", "watch-off"] {
            fs::write(data.path().join(name), "x").unwrap();
        }
        let watch = Watch::default();
        let mut watcher = Watcher::new(Memory::default());
        watcher.mute("tool:Example");
        let finding = |status| {
            Finding::new(
                "checkup.firewall",
                hu_core::Module::Protect,
                hu_core::Area::Protection,
                status,
                "checkup.firewall.on",
            )
        };
        let start = OffsetDateTime::UNIX_EPOCH;
        watcher.settings(&[finding(hu_core::Status::Good)], &[], "1", start);
        *watch.lock() = Some(watcher);
        watch.forget(data.path()).unwrap();
        // The old baseline is gone: what is off now is not news.
        let mut after = watch.lock();
        let after = after.as_mut().unwrap();
        for minute in [1, 2] {
            let now = start + time::Duration::minutes(minute);
            let off = [finding(hu_core::Status::Urgent)];
            assert!(after.settings(&off, &[], "1", now).is_empty());
        }
        assert_eq!(after.muted(), 0);
        assert!(!data.path().join("events.jsonl").exists());
        assert!(!data.path().join("watch.json").exists());
        assert!(data.path().join("watch-off").exists());
    }
}

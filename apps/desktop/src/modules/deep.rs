//! Deep Clean: one scan, one review, one click, and a way back. The work is in
//! `hu-deepclean`; this puts the steps together and keeps what has to be kept.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use hu_app_updates::{WhichApp, Winget as _};
use hu_apps::orphaned::{self, Ask, Orphan};
use hu_apps::unused;
use hu_cleaner::holding::IfTaken;
use hu_cleaner::junk::Line;
use hu_cleaner::left_behind::{self, LeftFolder};
use hu_cleaner::{BatchId, Control, Locations, rules};
use hu_core::{Area, Catalog, Check, Finding, Module, PlainWords, Status, URGENT_CAP};
use hu_deepclean::steps::{
    AppUpdates, Chore, Chores, Emptying, Health, Installed, Junk, Leftovers, Moved, Orphaned,
    Pending, Ran, Sort, Startups, SystemUpdate, SystemUpdates, ThisBin, Threat, Threats,
};
use hu_deepclean::{
    After, Choice, Compared, Engine, Failed, History, Item, Progress, Review, Row, Saved, Step,
    StepId, Switches, compare,
};
use hu_fix::Problem;
use hu_ipc::Client;
use hu_maintenance::{FileCheck, RECENT_SECONDS};
use hu_scan::{Kind, Report as ScanReport};
use hu_sysinfo::list_file::ListFile;
use hu_sysinfo::startup::list_this_pc;
use hu_windows_update::{Candidate, Hold, Outcome, WhichUpdate, left_to_windows};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;
use tauri::ipc::Channel;
use time::OffsetDateTime;

use super::fixes::Trouble;
use crate::checks::Checks;
use crate::fixes;
use crate::folders::{self, Cleaner};
use crate::jobs::{Jobs, background, send};

/// A review this old no longer says what is on the PC.
const STALE: time::Duration = time::Duration::hours(24);

#[derive(Clone, Default)]
pub struct Deep(Arc<Shared>);

#[derive(Default)]
struct Shared {
    /// The last scan, until it is applied.
    scan: Mutex<Option<Scan>>,
    switches: Switches,
}

struct Scan {
    engine: Engine,
    review: Review,
    /// What the checks saw last.
    findings: Arc<Mutex<Vec<Finding>>>,
    /// The words of the language the scan was shown in.
    catalog: Arc<Catalog>,
}

impl Deep {
    fn scan(&self) -> std::sync::MutexGuard<'_, Option<Scan>> {
        self.0.scan.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepItemView {
    #[serde(flatten)]
    pub item: Item,
    pub words: PlainWords,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepFound {
    pub items: Vec<DeepItemView>,
    /// The scan was stopped or a part of it failed.
    pub incomplete: bool,
    /// Set if ticks the person saved then have been put back.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "bindings", ts(type = "string | null"))]
    pub saved_at: Option<OffsetDateTime>,
    /// Set if Windows has a restore point from the last day, which is relied on
    /// instead of making another.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "bindings", ts(type = "string | null"))]
    pub restore_point: Option<OffsetDateTime>,
    /// Windows' own clean-up and updates aren't offered until the PC has been
    /// restarted.
    pub restart_pending: bool,
    /// Windows updates aren't offered because Windows' settings say so.
    pub updates_held: Option<UpdatesHeld>,
    /// Updates that only Windows Update can install.
    pub updates_left: Vec<String>,
    /// Files the malware scan couldn't check.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub not_checked: u64,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub enum UpdatesHeld {
    Paused,
    Managed,
}

/// What a Deep Clean did. The last one is kept.
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepReport {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub rows: Vec<Row>,
    pub count: u64,
    pub bytes: u64,
    pub left_alone: u64,
    pub stopped: bool,
    /// The health score before and after, if it could be worked out.
    pub score_before: Option<u8>,
    pub score_after: Option<u8>,
    /// The way back.
    pub batches: Vec<BatchId>,
    pub changes: Vec<String>,
    /// What was ticked and didn't work.
    #[serde(default)]
    pub failed: Vec<DeepFailed>,
    /// Updates and repairs that a restart finishes.
    #[serde(default)]
    pub after_restart: Vec<String>,
    /// What was found out along the way, such as that Windows' files are fine.
    #[serde(default)]
    pub notes: Vec<String>,
    /// What still needs fixing, if the checks ran again.
    #[serde(default)]
    pub left: Option<DeepLeft>,
}

/// What the score alone can't say about before and after.
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepLeft {
    /// How many checks said that something needs fixing.
    pub to_fix_before: u32,
    pub to_fix_after: u32,
    /// Needed fixing before and couldn't be read afterwards.
    pub unread: u32,
    /// What is urgent still.
    pub urgent: Vec<String>,
    /// The score stays at this or below while anything is urgent.
    pub cap: u8,
}

impl DeepLeft {
    fn new(compared: &Compared, after: &After, catalog: &Catalog) -> Self {
        Self {
            to_fix_before: compared.to_fix_before,
            to_fix_after: after.to_fix,
            unread: after.unread,
            urgent: after.urgent.iter().map(|text| catalog.words(text).title).collect(),
            cap: URGENT_CAP,
        }
    }
}

/// How a click on "Apply selected" ended.
#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub enum DeepApplied {
    Finished {
        report: Box<DeepReport>,
    },
    /// The restore point that was ticked couldn't be made, so nothing was
    /// changed and the scan still holds.
    NoRestorePoint {
        reason: String,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepFailed {
    pub title: String,
    pub reason: String,
}

impl DeepFailed {
    fn new(failed: &Failed, catalog: &Catalog) -> Self {
        Self { title: catalog.words(&failed.text).title, reason: failed.reason.clone() }
    }
}

#[derive(Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/"))]
pub struct DeepUndone {
    pub files: u64,
    /// Files and settings that couldn't be put back.
    pub left: u64,
    pub settings: u64,
}

fn saved_file() -> Option<ListFile<Saved>> {
    Some(ListFile::new(folders::data()?.join("deep-saved.json"), 1))
}

fn report_file() -> Option<ListFile<DeepReport>> {
    Some(ListFile::new(folders::data()?.join("deep-report.json"), 1))
}

/// What the service sees of Windows' upkeep, asked once in a scan.
type Upkeep = Arc<dyn Fn() -> Result<hu_maintenance::State, String> + Send + Sync>;

fn upkeep(catalog: &Arc<Catalog>) -> Upkeep {
    let catalog = Arc::clone(catalog);
    let seen = OnceLock::new();
    Arc::new(move || {
        seen.get_or_init(|| {
            Client
                .look("windows.upkeep", Value::Null)
                .map_err(|problem| Trouble::new(&problem, &catalog).means)
        })
        .clone()
    })
}

/// The restore point Windows would rely on, rather than make another.
fn recent(restore_point: Option<i64>) -> Option<OffsetDateTime> {
    let made = OffsetDateTime::from_unix_timestamp(restore_point?).ok()?;
    ((OffsetDateTime::now_utc() - made).whole_seconds() < RECENT_SECONDS).then_some(made)
}

/// Why a change didn't happen. For a restore point and for Defender's list of
/// malware, the service's own sentence says what happened and what to do.
fn why(action: &str, problem: Problem, catalog: &Catalog) -> String {
    const SAYS_IT_ALL: [&str; 2] = ["windows.make-restore-point", "defender.update-definitions"];
    match problem {
        Problem::Failed { detail } if SAYS_IT_ALL.contains(&action) => detail,
        problem => Trouble::new(&problem, catalog).means,
    }
}

fn chore(key: &str, text: &str, action: &str, ticked: bool) -> Option<Chore> {
    let fix = fixes::offer(action, &Value::Null)?;
    Some(Chore { key: key.to_owned(), text: text.into(), fix, ticked })
}

/// What the service's check of Windows' files found.
fn files_found(catalog: &Catalog) -> Result<Ran, String> {
    let found: Option<FileCheck> = Client
        .look("windows.file-check", Value::Null)
        .map_err(|problem| Trouble::new(&problem, catalog).means)?;
    let say = |text: &str| Ran { found: Some(text.into()), restart: false };
    let why = |text: &str| catalog.words(&text.into()).means;
    match found {
        Some(FileCheck::Intact) => Ok(say("deep.files-intact")),
        Some(FileCheck::Repaired) => Ok(Ran { restart: true, ..say("deep.files-repaired") }),
        Some(FileCheck::Damaged) => Err(why("deep.files-damaged")),
        Some(FileCheck::Unknown) | None => Err(why("deep.files-unknown")),
    }
}

/// Windows' own upkeep, in the four places it has in the order of things.
fn upkeep_steps(upkeep: &Upkeep, catalog: &Arc<Catalog>) -> [Box<dyn Step>; 4] {
    let step = |id, list: Box<dyn FnMut() -> Result<Vec<Chore>, String> + Send>| {
        let catalog = Arc::clone(catalog);
        let run = Box::new(move |chore: &Chore, tell: &dyn Fn(Option<f64>)| {
            fixes::apply(&chore.fix.id, &chore.fix.params, &chore.text.id, tell)
                .map_err(|problem| why(&chore.fix.id, problem, &catalog))?;
            match chore.fix.id.as_str() {
                "windows.check-files" => files_found(&catalog),
                _ => Ok(Ran::default()),
            }
        });
        Box::new(Chores::new(id, list, run)) as Box<dyn Step>
    };
    let (restore, clearing) = (Arc::clone(upkeep), Arc::clone(upkeep));
    let checking = Arc::clone(upkeep);
    [
        step(
            StepId::RestorePoint,
            Box::new(move || {
                let state = restore()?;
                let needed = state.can_restore && recent(state.restore_point).is_none();
                let make = chore(
                    "upkeep/restore-point",
                    "deep.restore-point",
                    "windows.make-restore-point",
                    true,
                );
                Ok(make.into_iter().filter(|_| needed).collect())
            }),
        ),
        step(
            StepId::Windows,
            Box::new(move || {
                let waiting = clearing()?.restart_pending;
                // Not ticked: a recent update may no longer be removable.
                let components = chore(
                    "upkeep/components",
                    "deep.clean-components",
                    "windows.clean-components",
                    false,
                );
                let downloads = chore(
                    "upkeep/downloads",
                    "deep.clear-downloads",
                    "windows.clear-update-downloads",
                    true,
                );
                Ok(components.filter(|_| !waiting).into_iter().chain(downloads).collect())
            }),
        ),
        step(
            StepId::WindowsFiles,
            Box::new(move || {
                let waiting = checking()?.restart_pending;
                // Not ticked: it can take an hour.
                let check = chore("upkeep/files", "deep.check-files", "windows.check-files", false);
                Ok(check.into_iter().filter(|_| !waiting).collect())
            }),
        ),
        // Not ticked: Windows does this by itself every week, and it can take long.
        step(
            StepId::Drives,
            Box::new(|| {
                let drives = chore(
                    "upkeep/drives",
                    "deep.optimize-drives",
                    "windows.optimize-drives",
                    false,
                );
                Ok(drives.into_iter().collect())
            }),
        ),
    ]
}

fn engine(
    checks: Checks,
    findings: Arc<Mutex<Vec<Finding>>>,
    catalog: &Arc<Catalog>,
    upkeep: &Upkeep,
    offers: &Offers,
    scanned: &Scanned,
) -> Result<Engine, String> {
    let Cleaner { locations, guard, holding } = Cleaner::of_this_pc()?;
    let [junk, browser_data] =
        Junk::split(rules::all(&locations), Arc::new(guard), Arc::new(holding), SystemTime::now);
    let startups = Startups::new(
        Box::new(|| {
            list_this_pc().map_err(|error| format!("Hüter can't read what starts: {error}"))
        }),
        Box::new(|source, name| super::startup::switch(source, name, false)),
    );
    let words = Arc::clone(catalog);
    let (repairs, health) = Health::split(
        Box::new(move || {
            let found = checks.run();
            findings.lock().unwrap_or_else(PoisonError::into_inner).clone_from(&found);
            Ok(found)
        }),
        Box::new(move |finding, fix| {
            fixes::apply(&fix.id, &fix.params, &finding.text.id, &|_| ())
                .map(|record| record.map(|record| record.id))
                .map_err(|problem| why(&fix.id, problem, &words))
        }),
    );
    let mut steps: Vec<Box<dyn Step>> = vec![
        Box::new(threats(scanned)),
        Box::new(leftovers(catalog)),
        Box::new(repairs),
        Box::new(app_updates(catalog)),
        Box::new(system_updates(StepId::WindowsUpdates, offers, catalog)),
        Box::new(system_updates(StepId::Drivers, offers, catalog)),
        Box::new(startups),
        Box::new(junk),
        Box::new(browser_data),
        Box::new(Emptying::new(ThisBin)),
        Box::new(health),
    ];
    steps.extend(upkeep_steps(upkeep, catalog));
    let history = folders::data().map(|data| History::new(data.join("deep-times.json")));
    Ok(Engine::new(steps, history))
}

/// What Windows Update offers, asked once per scan.
#[derive(Clone, Default)]
struct Offered {
    updates: Vec<Candidate>,
    drivers: Vec<Candidate>,
    held: Option<UpdatesHeld>,
    left: Vec<String>,
}

type Offers = Arc<dyn Fn() -> Result<Offered, String> + Send + Sync>;

/// Asks Windows Update, unless its settings or a pending restart say not to.
/// The search can take minutes, and needs no administrator.
fn offers(upkeep: &Upkeep, catalog: &Arc<Catalog>) -> Offers {
    let (upkeep, catalog) = (Arc::clone(upkeep), Arc::clone(catalog));
    let seen = OnceLock::new();
    Arc::new(move || {
        seen.get_or_init(|| {
            let windows = hu_windows_update::this_pc();
            let explain = |problem| Trouble::new(&problem, &catalog).means;
            if let Some(hold) = windows.hold().map_err(explain)? {
                let held = match hold {
                    Hold::Paused => UpdatesHeld::Paused,
                    Hold::Managed => UpdatesHeld::Managed,
                };
                return Ok(Offered { held: Some(held), ..Offered::default() });
            }
            // Without the service the list is still worth showing.
            if upkeep().is_ok_and(|state| state.restart_pending) {
                return Ok(Offered::default());
            }
            // One search, so that the slow part happens once.
            let (ours, left): (Vec<_>, Vec<_>) = windows
                .pending()
                .map_err(explain)?
                .into_iter()
                .partition(|update| left_to_windows(update).is_none());
            let (updates, drivers) = ours.into_iter().partition(|update| update.software);
            let left = left.into_iter().map(|update| update.title).collect();
            Ok(Offered { updates, drivers, held: None, left })
        })
        .clone()
    })
}

/// The updates or the drivers that Windows offers, and how to install one.
fn system_updates(step: StepId, offers: &Offers, catalog: &Arc<Catalog>) -> SystemUpdates {
    let (offers, installing) = (Arc::clone(offers), Arc::clone(catalog));
    let drivers = step == StepId::Drivers;
    SystemUpdates::new(
        step,
        Box::new(move || {
            let found = offers()?;
            let wanted = if drivers { found.drivers } else { found.updates };
            Ok(wanted.iter().filter_map(system_update).collect())
        }),
        Box::new(move |update| {
            fixes::apply(&update.fix.id, &update.fix.params, "updates.windows.waiting", &|_| ())
                .map_err(|problem| Trouble::new(&problem, &installing).means)?;
            // The service installed it. If it can't say how that ended, Windows
            // still asks for the restart itself.
            let asked = json!({
                "id": update.fix.params["id"],
                "revision": update.fix.params["revision"],
            });
            let outcome: Option<Outcome> =
                Client.look("windows.update-outcome", asked).unwrap_or_default();
            Ok(match outcome {
                Some(Outcome::AfterRestart) => Installed::AfterRestart,
                _ => Installed::Now,
            })
        }),
    )
}

/// An update is ticked only if Windows would install it by itself, and a driver
/// never is.
fn system_update(found: &Candidate) -> Option<SystemUpdate> {
    let which =
        WhichUpdate { id: found.id.clone(), revision: found.revision, title: found.title.clone() };
    // One the action doesn't accept as an update isn't offered.
    let action = if found.software { "windows.install-update" } else { "windows.install-driver" };
    let mut fix = fixes::offer(action, &json!(which))?;
    fix.needs.restart = found.always_restarts;
    Some(SystemUpdate {
        id: found.id.clone(),
        title: found.title.clone(),
        bytes: found.bytes,
        ticked: found.software && found.automatic && !found.optional,
        fix,
    })
}

/// What the last scan of a Deep Clean saw.
type Scanned = Arc<Mutex<Option<ScanReport>>>;

fn threat(file: &hu_scan::Found) -> Threat {
    let sort = match file.kind() {
        _ if file.probably_mistaken => Sort::ProbablyMistaken,
        Kind::Malware => Sort::Malware,
        Kind::Unwanted => Sort::Unwanted,
        Kind::Test => Sort::Test,
    };
    // The most serious of the rules that flagged it.
    let rule = file
        .detections
        .iter()
        .max_by_key(|detection| detection.kind)
        .map_or_else(String::new, |detection| detection.rule.clone());
    Threat { id: file.id, path: hu_scan::report::path_text(&file.path), rule, sort }
}

/// The quick malware scan, and the way to quarantine for what it flags.
fn threats(scanned: &Scanned) -> Threats {
    let (seen, moving) = (Arc::clone(scanned), Arc::clone(scanned));
    Threats::new(
        Box::new(move |stop, progress| {
            let report = super::scan::quick_scan(stop, &|now| progress(now.checked))?;
            let found = report.found.iter().map(threat).collect();
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(report);
            Ok(found)
        }),
        Box::new(move |id| {
            let scanned = moving.lock().unwrap_or_else(PoisonError::into_inner);
            let report = scanned.as_ref().ok_or("Scan again first.")?;
            let file = report.found.iter().find(|file| file.id == id).ok_or("Scan again first.")?;
            super::scan::quarantine_found(file)
        }),
    )
}

/// The folders of libraries that nothing uses, as far as can be seen now.
fn orphans(control: &Control<'_>) -> Result<Vec<Orphan>, String> {
    let probe = hu_sysinfo::probe::this_pc();
    let installed = hu_apps::installed::list(&*probe)
        .map_err(|error| format!("Hüter can't read Windows' list of apps: {error}"))?;
    let locations = Locations::of_this_pc();
    let mut references = unused::references(&*probe, &installed, &locations);
    unused::add_shortcuts_and_tasks(&mut references, &locations);
    let now = SystemTime::now();
    let search = unused::find(&installed, &references, &locations, &unused::maker, control, now);
    let ask = Ask { maker: &unused::maker, signers: &orphaned::signers, in_use: &orphaned::in_use };
    Ok(orphaned::find(&search, &locations, &ask))
}

/// Checks the chosen folders once more and moves those that still pass.
fn hold_orphans(wanted: &[String], catalog: &Catalog) -> Result<Moved, String> {
    let control = Control::unattended();
    let now_orphaned = orphans(&control)?;
    let Cleaner { guard, holding, .. } = Cleaner::of_this_pc()?;
    let mut moved = Moved::default();
    let mut folders = Vec::new();
    for folder in wanted {
        let looked = now_orphaned
            .iter()
            .find(|orphan| hu_cleaner::path_serde::readable(&orphan.folder) == *folder)
            .ok_or_else(|| catalog.words(&"deep.leftover-changed".into()).means)
            .and_then(|orphan| {
                let looked = LeftFolder::look(&orphan.folder, &guard, &control)
                    .map_err(|reason| reason.to_string())?;
                // Whole or not at all: a half-moved folder helps nobody.
                if looked.files() != orphan.files || looked.unreadable_folders > 0 {
                    return Err(catalog.words(&"deep.leftover-changed".into()).means);
                }
                Ok(looked)
            });
        match looked {
            Ok(looked) => folders.push(looked),
            Err(reason) => moved.stayed.push((folder.clone(), reason)),
        }
    }
    if folders.is_empty() {
        return Ok(moved);
    }
    let folders: Vec<&LeftFolder> = folders.iter().collect();
    let held = left_behind::hold(&folders, &[], &guard, &holding, &control, SystemTime::now())
        .map_err(|error| format!("Hüter couldn't move them: {error}"))?;
    moved.files = held.files;
    moved.bytes = held.bytes;
    moved.left_alone = held.skipped.len() as u64;
    moved.batch = held.batch;
    Ok(moved)
}

fn leftovers(catalog: &Arc<Catalog>) -> Leftovers {
    let catalog = Arc::clone(catalog);
    Leftovers::new(
        Box::new(|| {
            Ok(orphans(&Control::unattended())?
                .into_iter()
                .map(|orphan| Orphaned {
                    folder: hu_cleaner::path_serde::readable(&orphan.folder),
                    bytes: orphan.bytes,
                    files: orphan.files,
                })
                .collect())
        }),
        Box::new(move |wanted| hold_orphans(wanted, &catalog)),
    )
}

/// The apps with a newer version, and how to install one.
fn app_updates(catalog: &Arc<Catalog>) -> AppUpdates {
    let (listing, installing) = (Arc::clone(catalog), Arc::clone(catalog));
    AppUpdates::new(
        Box::new(move || {
            let updates = fixes::app_updates()
                .updates()
                .map_err(|problem| Trouble::new(&problem, &listing).means)?;
            // An entry the action doesn't accept as an app isn't offered.
            Ok(updates
                .iter()
                .filter_map(|update| {
                    let fix = fixes::offer("app.update", &json!(WhichApp::from(update)))?;
                    Some(Pending {
                        id: update.id.clone(),
                        name: update.name.clone(),
                        installed: update.installed.clone(),
                        available: update.available.clone(),
                        fix,
                    })
                })
                .collect())
        }),
        Box::new(move |app| {
            fixes::apply(&app.fix.id, &app.fix.params, "updates.apps.some", &|_| ())
                .map(|_| ())
                .map_err(|problem| Trouble::new(&problem, &installing).means)
        }),
    )
}

/// Scans. Changes nothing.
#[tauri::command]
pub async fn deep_find(
    language: String,
    progress: Channel<Progress>,
    deep: State<'_, Deep>,
    jobs: State<'_, Jobs>,
    checks: State<'_, Checks>,
) -> Result<DeepFound, String> {
    let deep = deep.inner().clone();
    let checks = checks.inner().clone();
    jobs.run(move |_| {
        let catalog = Arc::new(Catalog::load(&language).map_err(|e| e.to_string())?);
        *deep.scan() = None;
        let findings = Arc::default();
        let seen = upkeep(&catalog);
        let offered = offers(&seen, &catalog);
        let scanned = Scanned::default();
        let mut engine =
            engine(checks, Arc::clone(&findings), &catalog, &seen, &offered, &scanned)?;
        let saved = saved_file().and_then(|file| file.read().ok()?.pop());
        let review = engine.find(&deep.0.switches, saved.as_ref(), &|now| {
            send(&progress, now.clone());
        });
        let found = DeepFound {
            items: review
                .items
                .iter()
                .map(|item| DeepItemView { words: catalog.words(&item.text), item: item.clone() })
                .collect(),
            incomplete: review.incomplete,
            saved_at: saved.map(|saved| saved.at),
            restore_point: seen().ok().and_then(|state| recent(state.restore_point)),
            restart_pending: seen().is_ok_and(|state| state.restart_pending),
            updates_held: offered().ok().and_then(|found| found.held),
            updates_left: offered().map(|found| found.left).unwrap_or_default(),
            not_checked: scanned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .map_or(0, |report| report.not_checked_total),
        };
        *deep.scan() = Some(Scan { engine, review, findings, catalog });
        Ok(found)
    })
    .await
}

const PAGE: usize = 100;

/// One page of an item's files, biggest first.
#[tauri::command]
pub async fn deep_files(
    key: String,
    from: usize,
    deep: State<'_, Deep>,
) -> Result<Vec<Line>, String> {
    let scan = deep.scan();
    let scan = scan.as_ref().ok_or("Scan first.")?;
    Ok(scan.engine.files(&key, from, PAGE))
}

/// Does what the person ticked, and nothing else. A restore point that was
/// ticked and can't be made ends the run before anything changes.
#[tauri::command]
pub async fn deep_apply(
    choices: Vec<Choice>,
    progress: Channel<Progress>,
    deep: State<'_, Deep>,
    jobs: State<'_, Jobs>,
) -> Result<DeepApplied, String> {
    let deep = deep.inner().clone();
    jobs.run(move |_| {
        // Taken, so that one scan can't be applied twice.
        let mut scan = deep.scan().take().ok_or("Scan first.")?;
        if OffsetDateTime::now_utc() - scan.review.at > STALE {
            return Err("This scan is more than a day old. Scan again.".to_owned());
        }
        // Empty until the checks run again at the end.
        let before =
            std::mem::take(&mut *scan.findings.lock().unwrap_or_else(PoisonError::into_inner));
        let done = scan.engine.apply(&scan.review, &choices, &deep.0.switches, &|now| {
            send(&progress, now.clone());
        });
        if let Some(reason) = done.no_restore_point {
            // Nothing was changed, so the person can apply the same scan again.
            *scan.findings.lock().unwrap_or_else(PoisonError::into_inner) = before;
            *deep.scan() = Some(scan);
            return Ok(DeepApplied::NoRestorePoint { reason });
        }
        let compared =
            compare(&before, &scan.findings.lock().unwrap_or_else(PoisonError::into_inner));
        let report = DeepReport {
            at: OffsetDateTime::now_utc(),
            rows: done.rows,
            count: done.count,
            bytes: done.bytes,
            left_alone: done.left_alone,
            stopped: done.stopped,
            score_before: compared.score_before,
            score_after: compared.after.as_ref().and_then(|after| after.score),
            batches: done.batches,
            changes: done.changes,
            failed: done.failed.iter().map(|f| DeepFailed::new(f, &scan.catalog)).collect(),
            after_restart: done
                .after_restart
                .iter()
                .map(|text| scan.catalog.words(text).title)
                .collect(),
            notes: done.notes.iter().map(|text| scan.catalog.words(text).title).collect(),
            left: compared
                .after
                .as_ref()
                .map(|after| DeepLeft::new(&compared, after, &scan.catalog)),
        };
        // The files and settings have their own lines in the undo history, so
        // not keeping the report loses no way back.
        let _ = report_file().map(|file| file.write(std::slice::from_ref(&report)));
        let _ = saved_file().map(|file| file.clear());
        Ok(DeepApplied::Finished { report: Box::new(report) })
    })
    .await
}

#[tauri::command]
pub fn deep_pause(paused: bool, deep: State<'_, Deep>) {
    deep.0.switches.pause(paused);
}

#[tauri::command]
pub fn deep_skip(deep: State<'_, Deep>) {
    deep.0.switches.skip();
}

#[tauri::command]
pub fn deep_stop(deep: State<'_, Deep>) {
    deep.0.switches.stop();
}

/// Whether to go on while a game or a film fills the screen.
#[tauri::command]
pub fn deep_keep_going(keep_going: bool, deep: State<'_, Deep>) {
    deep.0.switches.keep_going_during_games(keep_going);
}

/// Keeps the ticks for later.
#[tauri::command]
pub async fn deep_save(choices: Vec<Choice>, deep: State<'_, Deep>) -> Result<(), String> {
    let deep = deep.inner().clone();
    background(move || {
        let saved = deep.scan().as_ref().ok_or("Scan first.")?.engine.save(&choices);
        saved_file()
            .ok_or(folders::NO_FOLDER)?
            .write(&[saved])
            .map_err(|error| format!("Hüter couldn't keep your choices: {error}"))
    })
    .await
}

#[tauri::command]
pub async fn deep_forget_saved() -> Result<(), String> {
    background(|| match saved_file() {
        Some(file) => file.clear().map_err(|error| format!("They're still there: {error}")),
        None => Ok(()),
    })
    .await
}

/// After this long, a Deep Clean is worth suggesting.
const SUGGEST_AFTER: time::Duration = time::Duration::days(7);

/// A quiet suggestion, never a warning and never a schedule: it has no effect on
/// the score, and nothing is cleaned without a click.
pub struct LastDeepCleanCheck;

fn last_clean_finding(last: Result<Option<OffsetDateTime>, ()>, now: OffsetDateTime) -> Finding {
    let (status, id) = match last {
        Err(()) => (Status::Unknown, "clean.last.unknown"),
        Ok(None) => (Status::Info, "clean.last.never"),
        Ok(Some(at)) if now - at > SUGGEST_AFTER => (Status::Info, "clean.last.old"),
        Ok(Some(_)) => (Status::Good, "clean.last.recent"),
    };
    Finding::new("clean.last", Module::Clean, Area::Device, status, id)
}

impl Check for LastDeepCleanCheck {
    fn id(&self) -> &str {
        "clean.last"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Device
    }

    fn run(&self) -> Finding {
        let last = report_file().ok_or(()).and_then(|file| {
            file.read().map(|mut reports| reports.pop().map(|report| report.at)).map_err(drop)
        });
        last_clean_finding(last, OffsetDateTime::now_utc())
    }
}

/// The last Deep Clean on this PC, if any.
#[tauri::command]
pub async fn deep_report() -> Result<Option<DeepReport>, String> {
    background(|| match report_file() {
        Some(file) => file
            .read()
            .map(|mut reports| reports.pop())
            .map_err(|error| format!("Hüter can't read the last report: {error}")),
        None => Ok(None),
    })
    .await
}

/// Puts back every file and setting of the last Deep Clean that still can be.
#[tauri::command]
pub async fn deep_undo_all(jobs: State<'_, Jobs>) -> Result<DeepUndone, String> {
    jobs.run(|_| {
        let file = report_file().ok_or(folders::NO_FOLDER)?;
        let mut report = file
            .read()
            .map_err(|error| format!("Hüter can't read the last report: {error}"))?
            .pop()
            .ok_or("There is no Deep Clean to undo.")?;
        let holding = Cleaner::of_this_pc()?.holding;
        let mut undone = DeepUndone::default();
        for &batch in &report.batches {
            match holding.restore(batch, None, IfTaken::Skip) {
                Ok(restored) => {
                    undone.files += restored.files;
                    undone.left += restored.skipped.len() as u64;
                }
                // Already brought back, or deleted for good.
                Err(_) => undone.left += 1,
            }
        }
        // The last change first, as each may build on the one before. The settings
        // go together, so that Windows asks for permission once.
        let mut settings = Vec::new();
        for change in report.changes.iter().rev() {
            match super::undo::is_listed(change) {
                Ok(false) => settings.push(change.clone()),
                Ok(true) if super::undo::undo_change(change).is_ok() => undone.settings += 1,
                _ => undone.left += 1,
            }
        }
        let asked = settings.len();
        let back = fixes::undo_all(settings);
        undone.settings += back as u64;
        undone.left += (asked - back) as u64;
        // Keep only what can still be brought back, so that the report doesn't
        // offer to undo it a second time. If this fails, the offer just stays.
        if let Ok(held) = holding.batches() {
            report.batches.retain(|id| held.iter().any(|batch| batch.id == *id));
        }
        if let Ok(mut records) = folders::changes()
            .and_then(|changes| changes.list.read().map_err(|error| error.to_string()))
        {
            let (fixed, unread) = fixes::history();
            records.extend(fixed);
            let now = OffsetDateTime::now_utc();
            // A change that couldn't be looked up stays, to be tried again.
            report.changes.retain(|id| match records.iter().find(|record| record.id == *id) {
                Some(record) => record.can_undo(now),
                None => unread.is_some(),
            });
        }
        let _ = file.write(std::slice::from_ref(&report));
        Ok(undone)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_point_and_new_definitions_that_fail_are_told_in_one_piece() {
        let catalog = Catalog::load("en").unwrap();
        let said = "System Protection is off.";
        for action in ["windows.make-restore-point", "defender.update-definitions"] {
            assert_eq!(why(action, Problem::failed(said), &catalog), said);
            // Other problems keep their own words.
            let gone = why(action, Problem::NoService, &catalog);
            assert!(gone.contains("Installing Hüter again"), "{gone}");
        }
        let other = why("firewall.turn-on", Problem::failed(said), &catalog);
        assert!(other.starts_with("Nothing was changed."), "{other}");
    }
}

#[cfg(test)]
mod last_clean_tests {
    use super::*;

    #[test]
    fn suggests_a_clean_only_after_a_week_and_never_warns() {
        let now = OffsetDateTime::now_utc();
        let status = |last| last_clean_finding(last, now).status;
        assert_eq!(status(Ok(None)), Status::Info);
        assert_eq!(status(Ok(Some(now - time::Duration::days(8)))), Status::Info);
        assert_eq!(status(Ok(Some(now - time::Duration::days(6)))), Status::Good);
        assert_eq!(status(Err(())), Status::Unknown);
    }
}

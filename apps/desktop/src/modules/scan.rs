//! Scan & remove: look, choose, move to quarantine, bring back.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;

use hu_cleaner::Locations;
use hu_core::{Area, Check, Finding, Module, Status};
use hu_quarantine::{Error, IfTaken, Item, ItemId, Quarantine, State as Held};
use hu_scan::allow::AllowList;
use hu_scan::bundle::Bundle;
use hu_scan::hashes::from_hex;
use hu_scan::places::{Known, program_in, quick};
use hu_scan::pool::WorkerSetup;
use hu_scan::{Detection, LastScan, Progress, Report, Scanner, clamav, defender, finding};
use hu_sysinfo::probe::Row;
use hu_watch::look::Stick;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{Runtime, State};
use time::OffsetDateTime;

use super::clean::Shown;
use super::drive::dialog;
use crate::folders::{Scanning, threat_data};
use crate::jobs::{Jobs, background, send};

/// What the person picked, in Windows' own dialog or by dropping it on the
/// window. The screen never names a path.
#[derive(Default)]
pub struct Picked(Mutex<Vec<PathBuf>>);

impl Picked {
    fn set(&self, paths: Vec<PathBuf>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = paths;
    }
}

/// How many dropped files and folders one scan takes.
const MOST_DROPPED: usize = 100;

/// What Windows' right-click menu or a drop on the window asked to scan, until
/// the screen takes it.
#[derive(Default)]
pub struct Asked(Mutex<Option<Request>>);

#[derive(Default)]
struct Request {
    paths: Vec<PathBuf>,
    /// How many of those asked for were left out.
    skipped: usize,
}

impl Asked {
    /// From the right-click menu or the command line.
    pub fn set(&self, path: Option<PathBuf>) {
        let request = path.map(|path| Request { paths: vec![path], skipped: 0 });
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = request;
    }

    /// What was dropped on the window. Only absolute paths that exist are kept,
    /// and no more than [`MOST_DROPPED`]. Anything that can drag onto the window
    /// can do this, so all it can lead to is a scan, which only reads.
    pub fn set_dropped(&self, dropped: &[PathBuf]) {
        if dropped.is_empty() {
            return;
        }
        let usable = dropped.iter().filter(|path| path.is_absolute() && path.exists());
        let paths: Vec<PathBuf> = usable.take(MOST_DROPPED).cloned().collect();
        let skipped = dropped.len() - paths.len();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Request { paths, skipped });
    }

    fn take(&self) -> Option<Request> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The path after `--scan`, if it is one that exists. Anyone can start the app
/// with any argument, so all it can lead to is a scan, which only reads.
pub fn asked_path(arguments: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    let mut arguments = arguments.into_iter().skip_while(|argument| argument != "--scan");
    let path = arguments.nth(1)?;
    // Windows reads the quote after `"D:\"` as part of the path.
    let path = match path.to_str().and_then(|text| text.strip_suffix('"')) {
        Some(drive) => PathBuf::from(format!(r"{drive}\")),
        None => PathBuf::from(path),
    };
    (path.is_absolute() && path.exists()).then_some(path)
}

/// What the right-click menu or a drop asked to scan.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct AskedFor {
    /// How many files and folders there are to scan. 0 if none could be used.
    pub count: usize,
    /// How many were left out: gone, not a full path, or too many at once.
    pub skipped: usize,
}

/// What was asked to be scanned, once. `scan_start` with `picked` then scans it.
#[tauri::command]
pub fn scan_asked(asked: State<'_, Asked>, picked: State<'_, Picked>) -> Option<AskedFor> {
    let Request { paths, skipped } = asked.take()?;
    let count = paths.len();
    if count > 0 {
        picked.set(paths);
    }
    Some(AskedFor { count, skipped })
}

/// Picks the USB drive of a `watch.stick.new` event for `scan_start` with
/// `picked`, and returns its name. Only the serial number in `about` is used:
/// the drive is looked up again, because its letter may have changed.
#[tauri::command]
pub async fn scan_stick(about: String, picked: State<'_, Picked>) -> Result<String, String> {
    let stick = background(move || {
        let probe = hu_sysinfo::probe::this_pc();
        let sticks = hu_watch::look::sticks(&*probe).map_err(|error| {
            format!("Hüter can't see which drives Windows has plugged in: {error}.")
        })?;
        stick_of(&about, sticks)
    })
    .await?;
    picked.set(vec![format!("{}\\", stick.drive).into()]);
    Ok(if stick.label.is_empty() { stick.drive } else { stick.label })
}

/// The plugged-in drive that `about`, such as `stick:1234ABCD`, speaks of.
fn stick_of(about: &str, sticks: Vec<Stick>) -> Result<Stick, String> {
    let serial = about.strip_prefix("stick:").ok_or("That isn't a USB drive.")?;
    let is_letter =
        |drive: &str| matches!(drive.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic());
    sticks
        .into_iter()
        .find(|stick| stick.serial == serial && is_letter(&stick.drive))
        .ok_or_else(|| "That USB drive isn't plugged in any more.".to_owned())
}

const QUICK: &str = "quick";
const PICKED: &str = "picked";

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct ScanSetup {
    /// Drives such as `C:`.
    pub drives: Vec<String>,
    pub clamav: bool,
    pub defender: bool,
    pub rules_version: String,
    /// How many files the person said are fine.
    pub allowed: usize,
    pub last: Option<LastView>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct LastView {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub started: OffsetDateTime,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub checked: u64,
    pub stopped: bool,
    pub still_there: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct QuarantineItem {
    pub id: ItemId,
    pub path: String,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub bytes: u64,
    pub detections: Vec<Detection>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub since: OffsetDateTime,
    pub state: Held,
}

impl From<(Item, Held)> for QuarantineItem {
    fn from((item, state): (Item, Held)) -> Self {
        Self {
            id: item.id,
            path: item.path_text(),
            bytes: item.bytes,
            detections: item.detections,
            since: item.since,
            state,
        }
    }
}

/// How moving files to quarantine went.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct Quarantined {
    /// Ids of the files in the report that are in quarantine now.
    pub moved: Vec<u32>,
    pub failed: Vec<NotMoved>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct NotMoved {
    pub file: u32,
    pub reason: String,
}

/// How putting a file back went.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct Restored {
    /// Where it is now. `None` if another file is in its old place.
    pub path: Option<String>,
}

/// What a scan can look at on this PC.
#[tauri::command]
pub async fn scan_setup() -> Result<ScanSetup, String> {
    background(|| {
        let files = Scanning::of_this_pc()?;
        let last = read_last(&files)?;
        Ok(ScanSetup {
            drives: drives(),
            clamav: clamav::installed().is_some(),
            defender: defender::installed().is_some(),
            rules_version: shipped()?.version.to_string(),
            allowed: allowed(&files)?.len(),
            last: last.map(|last| LastView {
                started: last.started,
                checked: last.checked,
                stopped: last.stopped,
                still_there: last.still_there(),
            }),
        })
    })
    .await
}

/// Lets the person pick a file or folder. Returns its name for the screen, or
/// nothing if they closed the dialog.
#[tauri::command]
pub async fn scan_pick<R: Runtime>(
    window: tauri::Window<R>,
    folder: bool,
    picked: State<'_, Picked>,
) -> Result<Option<String>, String> {
    let dialog = dialog(&window).set_title("Pick what to scan");
    let choice = if folder { dialog.pick_folder().await } else { dialog.pick_file().await };
    Ok(choice.map(|choice| {
        let path = choice.path().to_path_buf();
        let name = path.display().to_string();
        picked.set(vec![path]);
        name
    }))
}

/// Scans `quick`, `picked` or a drive such as `C:`. Changes nothing.
#[tauri::command]
pub async fn scan_start(
    place: String,
    with_clamav: bool,
    progress: Channel<Progress>,
    jobs: State<'_, Jobs>,
    picked: State<'_, Picked>,
    shown: State<'_, Shown<Report>>,
) -> Result<Report, String> {
    let shown = shown.inner().clone();
    let picked = picked.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
    jobs.run(move |stop| {
        let files = Scanning::of_this_pc()?;
        let roots = roots(&place, picked)?;
        let mut scanner = Scanner::new(worker()?, shipped()?, allowed(&files)?);
        scanner.skip.push(files.quarantine.clone());
        let mut report = scanner
            .scan(&roots, stop, &to_screen(progress))
            .map_err(|error| format!("The scan didn't start: {error}."))?;
        if let (true, false, Some(program)) = (with_clamav, report.stopped, clamav::installed()) {
            let answer = clamav::scan(&program, None, &roots, stop)
                .map_err(|error| format!("ClamAV didn't start: {error}."))?;
            report.add_clamav(&answer);
            report.stopped |= answer == clamav::Answer::Stopped;
        }
        LastScan::of(&report)
            .write(&files.last)
            .map_err(|error| format!("Hüter can't save the result: {error}."))?;
        Ok(Report::clone(&shown.set(report)))
    })
    .await
}

/// Sends progress to the screen, at most ten times a second.
fn to_screen(channel: Channel<Progress>) -> impl Fn(Progress) + Sync {
    let last = Mutex::new(None::<std::time::Instant>);
    move |progress| {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_none_or(|last| last.elapsed().as_millis() >= 100) {
            *last = Some(std::time::Instant::now());
            send(&channel, progress);
        }
    }
}

/// Moves files from the last report to quarantine.
#[tauri::command]
pub async fn scan_quarantine(
    chosen: Vec<u32>,
    jobs: State<'_, Jobs>,
    shown: State<'_, Shown<Report>>,
) -> Result<Quarantined, String> {
    let report = shown.get()?;
    jobs.run(move |_| {
        let files = Scanning::of_this_pc()?;
        let quarantine = quarantine(&files)?;
        let mut done = Quarantined { moved: Vec::new(), failed: Vec::new() };
        let mut settled = Vec::new();
        for file in report.found.iter().filter(|file| chosen.contains(&file.id)) {
            match quarantine.add(&file.path, &file.sha256, &file.detections) {
                Ok(_) => {
                    done.moved.push(file.id);
                    settled.push(file.path.as_path());
                }
                Err(error) => {
                    done.failed.push(NotMoved { file: file.id, reason: explain(&error) });
                }
            }
        }
        settle(&files, &settled)?;
        Ok(done)
    })
    .await
}

/// The person says that a file from the last report is fine.
#[tauri::command]
pub async fn scan_allow(file: u32, shown: State<'_, Shown<Report>>) -> Result<(), String> {
    let report = shown.get()?;
    background(move || {
        let file = report.found.iter().find(|f| f.id == file).ok_or("Scan again first.")?;
        let files = Scanning::of_this_pc()?;
        allow(&files, &file.sha256)?;
        settle(&files, &[&file.path])
    })
    .await
}

/// Forgets every file the person said is fine.
#[tauri::command]
pub async fn scan_allowed_forget() -> Result<(), String> {
    background(|| match std::fs::remove_file(Scanning::of_this_pc()?.allowed) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Hüter can't change its list: {error}."))
        }
        _ => Ok(()),
    })
    .await
}

/// Lets Microsoft Defender look at a file from the last report.
#[tauri::command]
pub async fn scan_ask_defender(
    file: u32,
    shown: State<'_, Shown<Report>>,
) -> Result<defender::Answer, String> {
    let report = shown.get()?;
    background(move || {
        let file = report.found.iter().find(|f| f.id == file).ok_or("Scan again first.")?;
        let Some(tool) = defender::installed() else { return Ok(defender::Answer::NoAnswer) };
        defender::ask(&tool, &file.path, &AtomicBool::new(false))
            .map_err(|error| format!("Defender didn't answer: {error}."))
    })
    .await
}

#[tauri::command]
pub async fn quarantine_items() -> Result<Vec<QuarantineItem>, String> {
    background(|| list(&quarantine(&Scanning::of_this_pc()?)?)).await
}

/// Puts a file back, and remembers that it is fine. With `keep_both` it goes
/// next to a newer file that took its place.
#[tauri::command]
pub async fn quarantine_restore(id: ItemId, keep_both: bool) -> Result<Restored, String> {
    background(move || {
        let files = Scanning::of_this_pc()?;
        let quarantine = quarantine(&files)?;
        let if_taken = if keep_both { IfTaken::KeepBoth } else { IfTaken::Stop };
        let item = quarantine.item(id).map_err(|error| explain(&error))?;
        match quarantine.restore(id, if_taken) {
            Ok(path) => {
                allow(&files, &item.sha256)?;
                Ok(Restored { path: Some(hu_scan::report::path_text(&path)) })
            }
            Err(Error::Taken) => Ok(Restored { path: None }),
            Err(error) => Err(explain(&error)),
        }
    })
    .await
}

/// Deletes a file in quarantine for good.
#[tauri::command]
pub async fn quarantine_delete(id: ItemId) -> Result<Vec<QuarantineItem>, String> {
    background(move || {
        let quarantine = quarantine(&Scanning::of_this_pc()?)?;
        quarantine.delete(id).map_err(|error| explain(&error))?;
        list(&quarantine)
    })
    .await
}

fn list(quarantine: &Quarantine) -> Result<Vec<QuarantineItem>, String> {
    let items = quarantine.items().map_err(|error| format!("Hüter can't read it: {error}."))?;
    Ok(items.into_iter().map(QuarantineItem::from).collect())
}

/// The scan behind a Deep Clean: the quick one, by Hüter's own rules. It is
/// kept as the last scan, as one from the screen is.
pub(super) fn quick_scan(
    stop: &AtomicBool,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Report, String> {
    let files = Scanning::of_this_pc()?;
    let mut scanner = Scanner::new(worker()?, shipped()?, allowed(&files)?);
    scanner.skip.push(files.quarantine.clone());
    let report = scanner
        .scan(&quick(&known()), stop, progress)
        .map_err(|error| format!("The scan didn't start: {error}."))?;
    LastScan::of(&report)
        .write(&files.last)
        .map_err(|error| format!("Hüter can't save the result: {error}."))?;
    Ok(report)
}

/// Moves a file that a scan found to quarantine.
pub(super) fn quarantine_found(file: &hu_scan::Found) -> Result<(), String> {
    let files = Scanning::of_this_pc()?;
    quarantine(&files)?
        .add(&file.path, &file.sha256, &file.detections)
        .map_err(|error| explain(&error))?;
    settle(&files, &[&file.path])
}

/// The last scan, for the overview.
pub struct LastScanCheck;

impl Check for LastScanCheck {
    fn id(&self) -> &str {
        "scan.last"
    }

    fn module(&self) -> Module {
        Module::Scan
    }

    fn area(&self) -> Area {
        Area::Protection
    }

    fn run(&self) -> Finding {
        let last = Scanning::of_this_pc().and_then(|files| read_last(&files));
        last.map(|last| finding(last.as_ref(), OffsetDateTime::now_utc())).unwrap_or_else(|_| {
            let (module, area) = (self.module(), self.area());
            Finding::new(self.id(), module, area, Status::Unknown, "scan.last.unknown")
        })
    }
}

fn drives() -> Vec<String> {
    let probe = hu_sysinfo::probe::this_pc();
    let volumes = hu_sysinfo::drives::volumes(&*probe).unwrap_or_default();
    volumes.iter().map(|volume| format!("{}:", volume.letter)).collect()
}

fn roots(place: &str, picked: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    match place {
        QUICK => Ok(quick(&known())),
        PICKED if picked.is_empty() => Err("Pick something first.".to_owned()),
        PICKED => Ok(picked),
        drive if drives().iter().any(|d| d == drive) => Ok(vec![format!("{drive}\\").into()]),
        drive => Err(format!("There is no drive {drive} any more.")),
    }
}

/// What Windows says about its folders, and about what starts or runs now.
fn known() -> Known {
    let locations = Locations::of_this_pc();
    let is_file = |path: &Path| path.is_file();
    let startup = hu_sysinfo::startup::list_this_pc().map(|s| s.items).unwrap_or_default();
    let mut programs: Vec<PathBuf> =
        startup.iter().filter_map(|item| program_in(&item.command, is_file)).collect();
    let running = hu_sysinfo::probe::this_pc()
        .query(r"ROOT\CIMV2", "SELECT ExecutablePath FROM Win32_Process")
        .unwrap_or_default();
    let path = |row: &Row| row.text("ExecutablePath").map(PathBuf::from);
    programs.extend(running.iter().filter_map(path));
    Known {
        local_app_data: locations.local_app_data,
        roaming_app_data: locations.roaming_app_data,
        program_data: locations.program_data,
        windows: locations.windows,
        personal: locations.personal,
        programs,
    }
}

fn worker() -> Result<PathBuf, String> {
    WorkerSetup::beside_this_program().map_err(|error| format!("The scanner is missing: {error}."))
}

pub(super) fn shipped() -> Result<Bundle, String> {
    threat_data()
        .map_err(|error| error.to_string())
        .and_then(|folder| Bundle::open_shipped(&folder).map_err(|error| error.to_string()))
        .map_err(|error| {
            format!("The threat data can't be used, so nothing can be scanned: {error}.")
        })
}

fn quarantine(files: &Scanning) -> Result<Quarantine, String> {
    Quarantine::open(&files.quarantine)
        .map_err(|error| format!("Hüter can't open its quarantine: {error}."))
}

fn allowed(files: &Scanning) -> Result<AllowList, String> {
    AllowList::open(&files.allowed)
        .map_err(|error| format!("Hüter can't read the files you allowed: {error}."))
}

fn allow(files: &Scanning, sha256: &str) -> Result<(), String> {
    let sha = from_hex(sha256).ok_or("The file has no fingerprint.")?;
    allowed(files)?
        .allow(sha)
        .map_err(|error| format!("Hüter can't remember that this file is fine: {error}."))
}

pub(super) fn read_last(files: &Scanning) -> Result<Option<LastScan>, String> {
    LastScan::read(&files.last).map_err(|error| format!("Hüter can't read the last scan: {error}."))
}

fn settle(files: &Scanning, paths: &[&Path]) -> Result<(), String> {
    let Some(mut last) = read_last(files)? else { return Ok(()) };
    for path in paths {
        last.settle(path);
    }
    last.write(&files.last).map_err(|error| format!("Hüter can't save the result: {error}."))
}

fn explain(error: &Error) -> String {
    use std::io::ErrorKind;
    match error {
        Error::Changed => "It changed after the scan. Scan again to be sure.".to_owned(),
        Error::Io(io) if io.kind() == ErrorKind::NotFound => "It is already gone.".to_owned(),
        Error::Io(io) if io.kind() == ErrorKind::PermissionDenied => {
            "Only an administrator can move it. Open Windows Security and scan it with \
             Microsoft Defender."
                .to_owned()
        }
        // Windows' "sharing violation" and "lock violation".
        Error::Io(io) if cfg!(windows) && matches!(io.raw_os_error(), Some(32 | 33)) => {
            "It is in use. Close the app that uses it, then try again.".to_owned()
        }
        other => format!("It didn't work: {other}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_path_that_exists_comes_from_the_right_click_menu() {
        let here = std::env::current_exe().expect("the test's own path");
        let ask =
            |arguments: &[&std::ffi::OsStr]| asked_path(arguments.iter().map(|a| (*a).to_owned()));
        let (program, scan) = ("huter-home".as_ref(), "--scan".as_ref());
        assert_eq!(ask(&[program, scan, here.as_os_str()]), Some(here.clone()));
        assert_eq!(ask(&[program]), None);
        assert_eq!(ask(&[program, scan]), None);
        assert_eq!(ask(&[program, here.as_os_str()]), None);
        assert_eq!(ask(&[program, scan, "not/a/full/path".as_ref()]), None);
    }

    #[test]
    fn only_full_paths_that_exist_are_taken_from_a_drop() {
        let here = std::env::current_exe().expect("the test's own path");
        let asked = Asked::default();
        asked.set_dropped(&[
            here.clone(),
            "Cargo.toml".into(),
            here.with_file_name("no such file"),
        ]);
        let request = asked.take().expect("something was dropped");
        assert_eq!((request.paths, request.skipped), (vec![here.clone()], 2));
        assert!(asked.take().is_none(), "it is handed over once");

        asked.set_dropped(&vec![here.clone(); MOST_DROPPED + 3]);
        let request = asked.take().expect("something was dropped");
        assert_eq!((request.paths.len(), request.skipped), (MOST_DROPPED, 3));

        // A drag of something that isn't a file, such as text, asks for nothing.
        asked.set_dropped(&[]);
        assert!(asked.take().is_none());
    }

    #[test]
    fn a_stick_is_found_again_by_its_serial_number_under_its_letter_of_now() {
        let stick = |drive: &str, serial: &str| Stick {
            drive: drive.to_owned(),
            label: String::new(),
            serial: serial.to_owned(),
        };
        let plugged_in = vec![stick("E:", "AAAA0000"), stick("G:", "1234ABCD")];
        let found = stick_of("stick:1234ABCD", plugged_in.clone());
        assert_eq!(found.map(|s| s.drive), Ok("G:".to_owned()));
        for about in ["stick:FFFF0000", "1234ABCD", "tool:AnyDesk", "stick:"] {
            assert!(stick_of(about, plugged_in.clone()).is_err(), "{about}");
        }
        assert!(stick_of("stick:1", vec![stick(r"C:\Users", "1")]).is_err());
    }

    #[test]
    fn a_picked_scan_takes_everything_that_was_picked() {
        let two = vec![PathBuf::from("/a"), PathBuf::from("/b")];
        assert_eq!(roots(PICKED, two.clone()), Ok(two));
        assert!(roots(PICKED, Vec::new()).is_err());
    }
}

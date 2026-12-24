//! Commands for backups on the "Drive & backups" screen. The work is done in
//! `hu-backup`.
//!
//! What to back up and where to restore to is always picked in the system's own
//! dialog, opened from here. The screen can't name a folder of its own.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use hu_backup::{
    BACKUP_FOLDER, Backup, CheckReport, Entry, Progress, RestoreReport, Row, RunReport, VaultPath,
    VersionInfo, in_folder,
    record::{LastBackup, Record},
};
use hu_vault::{
    Info, Vault,
    crypto::kdf::KdfParams,
    drives::{self, PluggedIn},
    trust::OsTrustStore,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, ipc::Channel};

use crate::{
    answer::{Answer, Problem, work},
    folders::IDENTIFIER,
};

use super::drive::{LOCK_AFTER, NewDrive, Unlock, dialog, lock, now, off_the_drive};

/// Where this PC keeps its note about backups: folders, place and last date.
pub fn record_file() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join(IDENTIFIER).join("backups.json"))
}

/// The open backup, and what is being done with it.
pub struct Backups {
    record: Option<PathBuf>,
    /// Held while a backup, restore or check runs.
    open: Mutex<Option<Open>>,
    stop: AtomicBool,
}

struct Open {
    backup: Backup,
    last_used: Instant,
    /// The files of the version that was looked at last.
    files: Option<(u64, Arc<Vec<Entry>>)>,
}

impl Backups {
    /// `record` is the file for this PC's note about backups.
    pub fn new(record: Option<PathBuf>) -> Self {
        Self { record, open: Mutex::default(), stop: AtomicBool::new(false) }
    }

    /// The file with this PC's note about backups.
    pub(super) fn record_path(&self) -> Option<&Path> {
        self.record.as_deref()
    }

    /// Deletes the note: which folders, where to, and when last. The backups
    /// themselves stay.
    pub(super) fn forget(&self) -> Result<(), String> {
        super::own_data::remove(&self.record.iter().cloned().collect::<Vec<_>>())
    }

    fn record(&self) -> Answer<(Record, &Path)> {
        let file = self.record.as_deref().ok_or_else(|| {
            Problem::new("no-record", "Hüter can't find a place on this PC for its settings.")
        })?;
        Ok((Record::load(file)?, file))
    }

    fn change_record(&self, change: impl FnOnce(&mut Record)) -> Answer<Record> {
        let (mut record, file) = self.record()?;
        change(&mut record);
        record.save(file)?;
        Ok(record)
    }
}

/// A place that has, or can get, a backup.
#[derive(Serialize)]
pub struct Place {
    /// The USB stick or folder.
    path: PathBuf,
    /// The folder the backup is in.
    folder: PathBuf,
    /// The USB stick, if it is one.
    stick: Option<PluggedIn>,
    backup: Option<Info>,
}

impl Place {
    fn of(path: &Path, stick: Option<PluggedIn>) -> Self {
        // Someone may pick the backup folder itself.
        let folder = if path.file_name().is_some_and(|name| name == BACKUP_FOLDER) {
            path.to_path_buf()
        } else {
            path.join(BACKUP_FOLDER)
        };
        Self { path: path.to_path_buf(), backup: Vault::inspect(&folder).ok(), folder, stick }
    }
}

/// What the screen shows before a backup is open.
#[derive(Serialize)]
pub struct Overview {
    folders: Vec<PathBuf>,
    places: Vec<Place>,
    last: Option<LastBackup>,
}

/// The open backup, as the screen shows it.
#[derive(Serialize)]
pub struct OpenBackup {
    info: Info,
    folder: PathBuf,
    read_only: bool,
    repairs: Vec<&'static str>,
    versions: Vec<VersionInfo>,
}

impl OpenBackup {
    fn of(backup: &Backup) -> Self {
        let vault = backup.vault();
        Self {
            info: vault.info(),
            folder: vault.folder().to_path_buf(),
            read_only: vault.is_read_only(),
            repairs: vault.repairs(),
            versions: backup.versions().to_vec(),
        }
    }
}

/// A new backup and what goes on its recovery card.
#[derive(Serialize)]
pub struct MadeBackup {
    backup: OpenBackup,
    recovery_code: String,
    setup_key: Option<String>,
}

/// Documents, pictures and desktop, until the person changes the list.
fn folders<R: Runtime>(app: &AppHandle<R>, record: &Record) -> Vec<PathBuf> {
    record.folders.clone().unwrap_or_else(|| {
        let path = app.path();
        [path.document_dir(), path.picture_dir(), path.desktop_dir()]
            .into_iter()
            .flatten()
            .filter(|folder| folder.is_dir())
            .collect()
    })
}

/// Uses the open backup and restarts its lock timer. Refuses to wait for
/// something that may take hours.
fn with_open<R: Runtime, T>(
    app: &AppHandle<R>,
    job: impl FnOnce(&mut Open, &Backups) -> Answer<T>,
) -> Answer<T> {
    let backups = app.state::<Backups>();
    let mut open = match backups.open.try_lock() {
        Ok(open) => open,
        Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(busy()),
    };
    let open = open
        .as_mut()
        .ok_or_else(|| Problem::new("locked", "The backup is locked. Open it again."))?;
    let result = job(open, &backups);
    open.last_used = Instant::now();
    result
}

fn busy() -> Problem {
    Problem::new("busy", "Hüter is still working on this backup. Wait for it, or stop it.")
}

fn keep_open<R: Runtime>(app: &AppHandle<R>, backup: Backup) -> OpenBackup {
    let shown = OpenBackup::of(&backup);
    let backups = app.state::<Backups>();
    // Only makes finding it again easier, so a failure doesn't matter.
    let _ = backups.change_record(|record| record.place = Some(shown.folder.clone()));
    let open = Open { backup, last_used: Instant::now(), files: None };
    if lock(&backups.open).replace(open).is_none() {
        let app = app.clone();
        std::thread::spawn(move || lock_when_idle(&app));
    }
    shown
}

fn lock_when_idle<R: Runtime>(app: &AppHandle<R>) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let backups = app.state::<Backups>();
        // Not idle if something is running.
        let Ok(mut open) = backups.open.try_lock() else { continue };
        match open.as_ref() {
            None => return,
            Some(o)
                if o.last_used.elapsed() >= LOCK_AFTER || !o.backup.vault().folder().exists() =>
            {
                *open = None;
                let _ = app.emit("backup-locked", ());
                return;
            }
            Some(_) => {}
        }
    }
}

/// Passes progress to the screen a few times per second, and stops when the
/// person asks for it.
fn report<'a>(
    backups: &'a Backups,
    channel: &'a Channel<Progress>,
) -> impl FnMut(Progress) -> bool + 'a {
    backups.stop.store(false, Ordering::Relaxed);
    let mut shown: Option<Instant> = None;
    move |progress| {
        if shown.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            shown = Some(Instant::now());
            let _ = channel.send(progress);
        }
        !backups.stop.load(Ordering::Relaxed)
    }
}

/// The folders to back up, and the places that have or can get a backup.
#[tauri::command]
pub async fn backup_overview<R: Runtime>(app: AppHandle<R>) -> Answer<Overview> {
    work(move || {
        let (record, _) = app.state::<Backups>().record()?;
        let mut places: Vec<Place> =
            drives::plugged_in().into_iter().map(|s| Place::of(&s.path.clone(), Some(s))).collect();
        // An external hard drive or a folder doesn't show up as a USB stick.
        if let Some(folder) = &record.place
            && !places.iter().any(|place| place.folder == *folder)
        {
            places.extend(Some(Place::of(folder, None)).filter(|place| place.backup.is_some()));
        }
        Ok(Overview { folders: folders(&app, &record), places, last: record.last })
    })
    .await
}

/// Adds a folder that the person picks to the ones that are backed up.
#[tauri::command]
pub async fn backup_add_folder<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
) -> Answer<Option<Vec<PathBuf>>> {
    let picked = dialog(&window).set_title("Pick a folder to back up").pick_folder().await;
    let Some(picked) = picked else { return Ok(None) };
    let backups = app.state::<Backups>();
    let record = backups.change_record(|record| {
        let mut now = folders(&app, record);
        if !now.iter().any(|folder| folder == picked.path()) {
            now.push(picked.path().to_path_buf());
        }
        record.folders = Some(now);
    })?;
    Ok(record.folders)
}

/// Takes a folder off the list. Nothing in it is changed.
#[tauri::command]
pub async fn backup_remove_folder<R: Runtime>(
    app: AppHandle<R>,
    folder: PathBuf,
) -> Answer<Vec<PathBuf>> {
    let backups = app.state::<Backups>();
    let record = backups.change_record(|record| {
        let mut now = folders(&app, record);
        now.retain(|f| *f != folder);
        record.folders = Some(now);
    })?;
    Ok(record.folders.unwrap_or_default())
}

/// Lets the person pick a drive or folder for a backup, or one that has one.
#[tauri::command]
pub async fn backup_pick_place<R: Runtime>(window: tauri::Window<R>) -> Answer<Option<Place>> {
    let picked =
        dialog(&window).set_title("Pick a drive or folder for the backup").pick_folder().await;
    Ok(picked.map(|folder| Place::of(folder.path(), None)))
}

/// Makes an empty backup. Only adds a folder; nothing is erased.
#[tauri::command]
pub async fn backup_create<R: Runtime>(app: AppHandle<R>, new: NewDrive) -> Answer<MadeBackup> {
    work(move || {
        let (made, setup_key) = new.make(&app, BACKUP_FOLDER, |folder, settings| {
            Backup::create(folder, settings, &OsTrustStore, now())
        })?;
        Ok(MadeBackup {
            recovery_code: made.recovery_code.to_text().to_string(),
            setup_key,
            backup: keep_open(&app, made.backup),
        })
    })
    .await
}

/// Opens a backup.
#[tauri::command]
pub async fn backup_unlock<R: Runtime>(app: AppHandle<R>, unlock: Unlock) -> Answer<OpenBackup> {
    work(move || {
        {
            // Lets go of one that is still open, so that it can be reopened.
            let backups = app.state::<Backups>();
            let Ok(mut open) = backups.open.try_lock() else { return Err(busy()) };
            *open = None;
        }
        Ok(keep_open(&app, Backup::open(unlock.open()?)?))
    })
    .await
}

/// The open backup, or nothing when it is locked.
#[tauri::command]
pub async fn backup_current<R: Runtime>(app: AppHandle<R>) -> Answer<Option<OpenBackup>> {
    match with_open(&app, |open, _| Ok(OpenBackup::of(&open.backup))) {
        Err(problem) if problem.code == "locked" => Ok(None),
        other => other.map(Some),
    }
}

/// Locks the open backup and wipes its keys from memory.
#[tauri::command]
pub async fn backup_lock(backups: State<'_, Backups>) -> Answer<()> {
    let Ok(mut open) = backups.open.try_lock() else { return Err(busy()) };
    *open = None;
    Ok(())
}

/// The note about the newest version, for the overview.
fn newest(backup: &Backup, intact: Option<bool>) -> Option<LastBackup> {
    backup.versions().first().map(|version| LastBackup {
        name: backup.vault().info().name,
        made: version.made,
        files: version.files,
        skipped: version.skipped,
        intact,
    })
}

/// Backs up the chosen folders as a new version.
#[tauri::command]
pub async fn backup_run<R: Runtime>(
    app: AppHandle<R>,
    progress: Channel<Progress>,
) -> Answer<RunReport> {
    work(move || {
        with_open(&app, |open, backups| {
            let folders = folders(&app, &backups.record()?.0);
            if folders.is_empty() {
                return Err(Problem::new("no-folders", "Pick at least one folder to back up."));
            }
            let pc = gethostname::gethostname().to_string_lossy().into_owned();
            let mut progress = report(backups, &progress);
            let done = open.backup.run(&folders, &pc, now(), &mut progress)?;
            if done.version.is_some() {
                let last = newest(&open.backup, done.tried.as_ref().map(|tried| tried.intact));
                backups.change_record(|record| record.last = last)?;
            }
            Ok(done)
        })
    })
    .await
}

/// Stops the backup, restore or check that is running.
#[tauri::command]
pub fn backup_stop(backups: State<'_, Backups>) {
    backups.stop.store(true, Ordering::Relaxed);
}

/// What is in a folder of a version, or at the top.
#[tauri::command]
pub async fn backup_files<R: Runtime>(
    app: AppHandle<R>,
    made: u64,
    folder: Option<VaultPath>,
) -> Answer<Vec<Row>> {
    work(move || {
        with_open(&app, |open, _| {
            let files = match &open.files {
                Some((version, files)) if *version == made => Arc::clone(files),
                _ => Arc::new(open.backup.files(made)?),
            };
            open.files = Some((made, Arc::clone(&files)));
            Ok(in_folder(&files, folder.as_ref()))
        })
    })
    .await
}

/// Restores a file, a folder or everything into a new folder, in a place that
/// the person picks.
#[tauri::command]
pub async fn backup_restore<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    made: u64,
    path: Option<VaultPath>,
    progress: Channel<Progress>,
) -> Answer<Option<RestoreReport>> {
    let picked =
        dialog(&window).set_title("Pick where to put the restored files").pick_folder().await;
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        with_open(&app, |open, backups| {
            off_the_drive(open.backup.vault().folder(), picked.path())?;
            let mut progress = report(backups, &progress);
            Ok(Some(open.backup.restore(made, path.as_ref(), picked.path(), &mut progress)?))
        })
    })
    .await
}

/// Reads a whole version and reports damage.
#[tauri::command]
pub async fn backup_check<R: Runtime>(
    app: AppHandle<R>,
    made: u64,
    progress: Channel<Progress>,
) -> Answer<CheckReport> {
    work(move || {
        with_open(&app, |open, backups| {
            let result = open.backup.check(made, &mut report(backups, &progress))?;
            if !result.stopped || !result.damaged.is_empty() {
                let intact = result.damaged.is_empty();
                backups.change_record(|record| {
                    if let Some(last) = record.last.as_mut().filter(|last| last.made == made) {
                        last.intact = Some(intact);
                    }
                })?;
            }
            Ok(result)
        })
    })
    .await
}

/// Removes a version for good. The other versions stay complete.
#[tauri::command]
pub async fn backup_remove_version<R: Runtime>(app: AppHandle<R>, made: u64) -> Answer<()> {
    work(move || {
        with_open(&app, |open, backups| {
            open.files = None;
            open.backup.remove_version(made)?;
            backups.change_record(|record| {
                if record.last.as_ref().is_some_and(|last| last.made == made) {
                    record.last = newest(&open.backup, None);
                }
            })?;
            Ok(())
        })
    })
    .await
}

/// Changes the password of the open backup.
#[tauri::command]
pub async fn backup_change_password<R: Runtime>(app: AppHandle<R>, password: String) -> Answer<()> {
    work(move || {
        let password = zeroize::Zeroizing::new(password);
        with_open(&app, |open, _| {
            Ok(open.backup.vault_mut().change_password(&password, KdfParams::RECOMMENDED)?)
        })
    })
    .await
}

/// Makes a new recovery code for the open backup. The old one stops working.
#[tauri::command]
pub async fn backup_new_recovery_code<R: Runtime>(app: AppHandle<R>) -> Answer<String> {
    work(move || {
        with_open(&app, |open, _| {
            Ok(open.backup.vault_mut().new_recovery_code()?.to_text().to_string())
        })
    })
    .await
}

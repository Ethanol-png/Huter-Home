#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

//! The Windows Update Agent, through its COM interfaces.

use std::sync::OnceLock;

use hu_fix::{Problem, Tell};
use time::OffsetDateTime;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::System::UpdateAgent::{
    ICategoryCollection, IUpdate, IUpdate3, IUpdateCollection, IUpdateInstaller2, IUpdateSearcher,
    IUpdateSession, UpdateCollection, UpdateSession, irbAlwaysRequiresReboot, orcSucceeded,
    orcSucceededWithErrors, utSoftware,
};
use windows_core::{BSTR, GUID, Interface};

use crate::{Allow, Candidate, Hold, Outcome, WindowsUpdates, paused_until};

pub struct ThisPc;

/// What is offered and not installed yet. Hidden updates are ones the person
/// turned away.
const WANTED: &str = "IsInstalled=0 and IsHidden=0 and Type='Software'";

/// The category Windows gives a new version of itself.
const UPGRADES: &str = "3689bdc8-b205-4af4-8d4a-a63924c5e9d5";

const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const SETTINGS: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

impl WindowsUpdates for ThisPc {
    fn hold(&self) -> Result<Option<Hold>, Problem> {
        if managed()? {
            return Ok(Some(Hold::Managed));
        }
        let until = read_text(SETTINGS, "PauseUpdatesExpiryTime")?;
        let paused = until.is_some_and(|value| paused_until(&value, OffsetDateTime::now_utc()));
        Ok(paused.then_some(Hold::Paused))
    }

    fn pending(&self) -> Result<Vec<Candidate>, Problem> {
        let session = session()?;
        let searcher = searcher(&session)?;
        let found = search(&searcher)?;
        (0..count(&found)?).map(|index| describe(&item(&found, index)?).map_err(problem)).collect()
    }

    fn install(
        &self,
        id: &str,
        revision: i32,
        allow: Allow<'_>,
        tell: Tell<'_>,
    ) -> Result<Outcome, Problem> {
        let session = session()?;
        let searcher = searcher(&session)?;
        // What the last search found is kept by Windows. Asking online again is
        // the slow part, so it happens only if that doesn't have the update.
        let update = match find(&searcher, false, id, revision) {
            Ok(Some(update)) => update,
            _ => find(&searcher, true, id, revision)?.ok_or_else(|| {
                Problem::failed("Windows no longer offers this update. Scan again")
            })?,
        };
        allow(&describe(&update).map_err(problem)?)?;
        tell(None);
        install_one(&session, &update)
    }
}

/// Keeps COM running until the program ends, so that any thread can use it.
fn com() -> Result<(), Problem> {
    static COM: OnceLock<bool> = OnceLock::new();
    // SAFETY: it only raises a count that Windows keeps.
    if !*COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok()) {
        return Err(Problem::failed("Windows' COM didn't start"));
    }
    Ok(())
}

fn create<T: Interface>(id: &GUID) -> Result<T, Problem> {
    com()?;
    // SAFETY: COM is running, and the type is checked by asking the object for it.
    unsafe { CoCreateInstance(id, None, CLSCTX_INPROC_SERVER) }.map_err(problem)
}

fn session() -> Result<IUpdateSession, Problem> {
    let session: IUpdateSession = create(&UpdateSession)?;
    // SAFETY: a plain call on a live object. The name shows up in Windows' log.
    unsafe { session.SetClientApplicationID(&BSTR::from("Hueter Home")) }.map_err(problem)?;
    Ok(session)
}

fn searcher(session: &IUpdateSession) -> Result<IUpdateSearcher, Problem> {
    // The update source isn't chosen here, so Windows uses the one the PC is set to.
    // SAFETY: a plain call on a live object.
    unsafe { session.CreateUpdateSearcher() }.map_err(problem)
}

fn search(searcher: &IUpdateSearcher) -> Result<IUpdateCollection, Problem> {
    // SAFETY: plain calls on live objects, with a criteria string that is ours.
    unsafe {
        let result = searcher.Search(&BSTR::from(WANTED)).map_err(problem)?;
        let code = result.ResultCode().map_err(problem)?;
        if code != orcSucceeded && code != orcSucceededWithErrors {
            return Err(Problem::failed("Windows Update couldn't list the updates"));
        }
        result.Updates().map_err(problem)
    }
}

fn count(updates: &IUpdateCollection) -> Result<i32, Problem> {
    // SAFETY: a plain call on a live object.
    unsafe { updates.Count() }.map_err(problem)
}

fn item(updates: &IUpdateCollection, index: i32) -> Result<IUpdate, Problem> {
    // SAFETY: the index is below the count.
    unsafe { updates.get_Item(index) }.map_err(problem)
}

fn find(
    searcher: &IUpdateSearcher,
    online: bool,
    id: &str,
    revision: i32,
) -> Result<Option<IUpdate>, Problem> {
    // SAFETY: a plain call on a live object.
    unsafe { searcher.SetOnline(online.into()) }.map_err(problem)?;
    let found = search(searcher)?;
    for index in 0..count(&found)? {
        let update = item(&found, index)?;
        let found = identity(&update).map_err(problem)?;
        if found.0.eq_ignore_ascii_case(id) && found.1 == revision {
            return Ok(Some(update));
        }
    }
    Ok(None)
}

fn identity(update: &IUpdate) -> windows_core::Result<(String, i32)> {
    // SAFETY: plain calls on live objects.
    unsafe {
        let identity = update.Identity()?;
        Ok((identity.UpdateID()?.to_string(), identity.RevisionNumber()?))
    }
}

fn upgrade(categories: &ICategoryCollection) -> windows_core::Result<bool> {
    // SAFETY: plain calls on live objects, with indexes below the count.
    unsafe {
        for index in 0..categories.Count()? {
            if categories.get_Item(index)?.CategoryID()?.to_string().eq_ignore_ascii_case(UPGRADES)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn describe(update: &IUpdate) -> windows_core::Result<Candidate> {
    let (id, revision) = identity(update)?;
    // SAFETY: plain calls on live objects. The size is a whole number of bytes,
    // so its DECIMAL holds it in the low 64 bits with no decimal places.
    unsafe {
        let behavior = update.InstallationBehavior()?;
        let size = update.MaxDownloadSize()?;
        let bytes = if size.Anonymous1.Anonymous.scale == 0 && size.Hi32 == 0 {
            size.Anonymous2.Lo64
        } else {
            0
        };
        Ok(Candidate {
            id,
            revision,
            title: update.Title()?.to_string(),
            bytes,
            software: update.Type()? == utSoftware,
            upgrade: upgrade(&update.Categories()?)?,
            licence_waiting: !update.EulaAccepted()?.as_bool(),
            asks_questions: behavior.CanRequestUserInput()?.as_bool(),
            always_restarts: behavior.RebootBehavior()? == irbAlwaysRequiresReboot,
            automatic: update.AutoSelectOnWebSites()?.as_bool(),
            // Only Windows 7 and newer say, and all that Hüter runs on do.
            optional: update.cast::<IUpdate3>().and_then(|u| u.BrowseOnly())?.as_bool(),
        })
    }
}

/// Downloads and installs one update that was found.
fn install_one(session: &IUpdateSession, update: &IUpdate) -> Result<Outcome, Problem> {
    let collection: IUpdateCollection = create(&UpdateCollection)?;
    // SAFETY: plain calls on live objects, on the one thread that made them.
    unsafe {
        collection.Add(update).map_err(problem)?;

        let installer = session.CreateUpdateInstaller().map_err(problem)?;
        if installer.IsBusy().map_err(problem)?.as_bool() {
            return Err(Problem::failed("Windows is installing something else. Try again later"));
        }
        if installer.RebootRequiredBeforeInstallation().map_err(problem)?.as_bool() {
            return Err(Problem::failed("Windows needs a restart before it can install this"));
        }

        let downloader = session.CreateUpdateDownloader().map_err(problem)?;
        downloader.SetUpdates(&collection).map_err(problem)?;
        let downloaded = downloader.Download().map_err(problem)?;
        let code = downloaded.ResultCode().map_err(problem)?;
        if code != orcSucceeded && code != orcSucceededWithErrors {
            let why = downloaded.HResult().unwrap_or_default();
            return Err(Problem::failed(format!("the download didn't work ({why:#010x})")));
        }

        installer.SetUpdates(&collection).map_err(problem)?;
        installer
            .cast::<IUpdateInstaller2>()
            .and_then(|quiet| quiet.SetForceQuiet(true.into()))
            .map_err(problem)?;
        let installed = installer.Install().map_err(problem)?;
        let result = installed.GetUpdateResult(0).map_err(problem)?;
        let code = result.ResultCode().map_err(problem)?;
        if code != orcSucceeded && code != orcSucceededWithErrors {
            let why = result.HResult().unwrap_or_default();
            return Err(Problem::failed(format!("Windows couldn't install it ({why:#010x})")));
        }
        Ok(if result.RebootRequired().map_err(problem)?.as_bool() {
            Outcome::AfterRestart
        } else {
            Outcome::Installed
        })
    }
}

/// Whether an organisation decides about updates: its own update server, or
/// policies that lock the person out of Windows Update.
fn managed() -> Result<bool, Problem> {
    let own_server = read_number(&format!(r"{POLICY}\AU"), "UseWUServer")? == Some(1)
        && read_text(POLICY, "WUServer")?.is_some();
    Ok(own_server
        || read_number(POLICY, "DisableWindowsUpdateAccess")? == Some(1)
        || read_number(POLICY, "SetDisableUXWUAccess")? == Some(1))
}

/// A value that isn't there is `None`.
fn read_text(key: &str, name: &str) -> Result<Option<String>, Problem> {
    read(key, |key| key.get_string(name))
}

fn read_number(key: &str, name: &str) -> Result<Option<u32>, Problem> {
    read(key, |key| key.get_u32(name))
}

fn read<T>(
    key: &str,
    value: impl FnOnce(&windows_registry::Key) -> windows_registry::Result<T>,
) -> Result<Option<T>, Problem> {
    /// The key or the value doesn't exist.
    const MISSING: i32 = 0x8007_0002_u32.cast_signed();
    match windows_registry::LOCAL_MACHINE.open(key).and_then(|key| value(&key)) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.code().0 == MISSING => Ok(None),
        Err(error) => Err(Problem::failed(error)),
    }
}

fn problem(error: windows_core::Error) -> Problem {
    Problem::failed(format!("Windows Update said no ({:#010x})", error.code().0))
}

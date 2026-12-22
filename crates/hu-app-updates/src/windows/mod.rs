#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

mod winget;

use std::sync::OnceLock;
use std::sync::mpsc;

use hu_fix::Problem;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows_core::{GUID, Interface};
use windows_future::{AsyncOperationProgressHandler, AsyncOperationWithProgressCompletedHandler};
use winget::{
    CatalogPackage, CompositeSearchBehavior, ConnectResultStatus,
    CreateCompositePackageCatalogOptions, FindPackagesOptions, FindPackagesResultStatus,
    InstallOptions, InstallProgress, InstallResultStatus, PackageInstallMode,
    PackageInstallProgressState, PackageManager, PredefinedPackageCatalog,
};

use crate::{Progress, Update, Winget};

pub struct ThisPc;

// winget runs as a program of its own, and makes these objects for others. The
// ids are in its source, in `ManagementDeploymentFactory.cs`.
const PACKAGE_MANAGER: GUID = GUID::from_u128(0xc53a4f16_787e_42a4_b304_29effb4bf597);
const FIND_OPTIONS: GUID = GUID::from_u128(0x572ded96_9c60_4526_8f92_ee7d91d38c1a);
const CATALOG_OPTIONS: GUID = GUID::from_u128(0x526534b8_7e46_47c8_8416_b1685c327d37);
const INSTALL_OPTIONS: GUID = GUID::from_u128(0x1095f097_eb96_453b_b4e6_1613637f3b14);

/// winget's "there is no such class": Windows came without it.
const NOT_REGISTERED: u32 = 0x8004_0154;

impl Winget for ThisPc {
    fn updates(&self) -> Result<Vec<Update>, Problem> {
        installed()?
            .iter()
            .filter(|app| app.IsUpdateAvailable().unwrap_or(false))
            .map(describe)
            .collect::<windows_core::Result<_>>()
            .map_err(problem)
    }

    fn install(&self, id: &str, progress: &mut dyn FnMut(Progress)) -> Result<(), Problem> {
        // Only an app that is installed and has an update. winget could install
        // anything.
        let app = installed()?
            .into_iter()
            .find(|app| {
                app.Id().is_ok_and(|found| found == id) && app.IsUpdateAvailable().unwrap_or(false)
            })
            .ok_or_else(|| Problem::bad_request("there is no update for that app"))?;
        let status = upgrade(&app, progress).map_err(problem)?;
        match status {
            (InstallResultStatus::Ok, _) => Ok(()),
            (InstallResultStatus::NoApplicableUpgrade, _) => Err(Problem::Unsupported),
            (InstallResultStatus::BlockedByPolicy, _) => Err(Problem::Managed),
            (InstallResultStatus::PackageAgreementsNotAccepted, _) => Err(Problem::failed(
                "the maker wants you to accept new terms first. Update it inside the app",
            )),
            (InstallResultStatus::DownloadError, detail) => {
                Err(Problem::failed(format!("the download didn't work ({detail})")))
            }
            (InstallResultStatus::InstallError, detail) => {
                Err(Problem::failed(format!("the app's own installer gave up ({detail})")))
            }
            (_, detail) => Err(Problem::failed(detail)),
        }
    }
}

fn create<T: Interface>(id: &GUID) -> Result<T, Problem> {
    static COM: OnceLock<bool> = OnceLock::new();
    // SAFETY: this keeps COM running until the program ends, so that any thread
    // can use it.
    if !COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok()) {
        return Err(Problem::failed("Windows' COM didn't start"));
    }
    // SAFETY: COM is running, and the type is checked by asking the object for it.
    unsafe { CoCreateInstance(id, None, CLSCTX_LOCAL_SERVER) }.map_err(problem)
}

/// Every installed app that winget knows, together with what its catalog says
/// about it.
fn installed() -> Result<Vec<CatalogPackage>, Problem> {
    let manager: PackageManager = create(&PACKAGE_MANAGER)?;
    let options: CreateCompositePackageCatalogOptions = create(&CATALOG_OPTIONS)?;
    let everything: FindPackagesOptions = create(&FIND_OPTIONS)?;
    let connect = || {
        // The open catalog with the makers' own installers. The Store updates its
        // apps by itself.
        let catalog =
            manager.GetPredefinedPackageCatalog(PredefinedPackageCatalog::OpenWindowsCatalog)?;
        options.Catalogs()?.Append(&catalog)?;
        options.SetCompositeSearchBehavior(CompositeSearchBehavior::LocalCatalogs)?;
        manager.CreateCompositePackageCatalog(&options)?.Connect()
    };
    let connected = connect().map_err(problem)?;
    if connected.Status().map_err(problem)? != ConnectResultStatus::Ok {
        return Err(Problem::failed("the list of apps can't be reached"));
    }
    let find = || connected.PackageCatalog()?.FindPackages(&everything);
    let found = find().map_err(problem)?;
    if found.Status().map_err(problem)? != FindPackagesResultStatus::Ok {
        return Err(Problem::failed("the list of apps can't be read"));
    }
    let matches = found.Matches().map_err(problem)?;
    matches
        .into_iter()
        .map(|found| found.CatalogPackage())
        .collect::<windows_core::Result<_>>()
        .map_err(problem)
}

fn describe(app: &CatalogPackage) -> windows_core::Result<Update> {
    let newest = app.DefaultInstallVersion()?;
    Ok(Update {
        id: app.Id()?.to_string(),
        name: app.Name()?.to_string(),
        // Older versions of winget don't say.
        publisher: newest.Publisher().unwrap_or_default().to_string(),
        installed: app.InstalledVersion()?.Version()?.to_string(),
        available: newest.Version()?.to_string(),
    })
}

/// Runs the update and returns how it ended, with a detail for the person.
fn upgrade(
    app: &CatalogPackage,
    progress: &mut dyn FnMut(Progress),
) -> windows_core::Result<(InstallResultStatus, String)> {
    let manager: PackageManager = create(&PACKAGE_MANAGER).map_err(broken)?;
    let options: InstallOptions = create(&INSTALL_OPTIONS).map_err(broken)?;
    options.SetPackageInstallMode(PackageInstallMode::Silent)?;
    let work = manager.UpgradePackageAsync(app, &options)?;

    // winget reports from a thread of its own. The channel brings that here, and
    // closes when the work ends.
    let (tell, told) = mpsc::channel();
    let done = tell.clone();
    work.SetProgress(&AsyncOperationProgressHandler::new(
        move |_, now: windows_core::Ref<'_, InstallProgress>| {
            let _ = tell.send(Some(*now));
            Ok(())
        },
    ))?;
    work.SetCompleted(&AsyncOperationWithProgressCompletedHandler::new(move |_, _| {
        let _ = done.send(None);
        Ok(())
    }))?;
    while let Ok(Some(now)) = told.recv() {
        progress(match now.State {
            PackageInstallProgressState::Queued => Progress::Waiting,
            PackageInstallProgressState::Downloading => {
                Progress::Downloading { done: now.DownloadProgress.clamp(0.0, 1.0) }
            }
            _ => Progress::Installing,
        });
    }
    let result = work.GetResults()?;
    let status = result.Status()?;
    let detail = match result.InstallerErrorCode() {
        Ok(code) if code != 0 => format!("its code is {code}"),
        _ => result.ExtendedErrorCode()?.message(),
    };
    Ok((status, detail))
}

fn problem(error: windows_core::Error) -> Problem {
    if error.code().0 as u32 == NOT_REGISTERED {
        Problem::Unsupported
    } else {
        Problem::failed(error)
    }
}

fn broken(problem: Problem) -> windows_core::Error {
    windows_core::Error::new(windows_core::HRESULT(-1), problem.to_string())
}

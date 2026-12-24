//! OpenWrt itself: updates, and the first image for a router that still has its
//! maker's software. Only images that OpenWrt signed, only for the exact model.

use std::path::PathBuf;

use hu_router::claim::identify;
use hu_router::client::Client;
use hu_router::firmware::{
    FirstError, ImageError, Mirror, ReleaseError, Source, SourceError, TrustedKey, VerifiedImage,
    find_first,
};
use hu_router::flash::{Direction, FlashError, FlashPlan, Step};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime};
use zeroize::Zeroizing;

use super::{Router, Routers, lock, overview};
use crate::answer::{Answer, Problem, work};
use crate::modules::drive::dialog;

macro_rules! firmware_problems {
    ($($error:ty),*) => {$(
        impl From<$error> for Problem {
            fn from(error: $error) -> Self {
                Self::from_error("firmware", &error)
            }
        }
    )*};
}

firmware_problems!(ReleaseError, ImageError);

impl From<SourceError> for Problem {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::Download(_) => Self::new(
                "offline",
                "Hüter couldn't reach OpenWrt's download server. Check the internet connection and try again.",
            ),
            SourceError::Interrupted(_) => Self::new(
                "offline",
                "The download from OpenWrt's server broke off. Check the internet connection and try again.",
            ),
            other => Self::from_error("firmware", &other),
        }
    }
}

impl From<FirstError> for Problem {
    fn from(error: FirstError) -> Self {
        match error {
            FirstError::Source(error) => error.into(),
            FirstError::WhichVersion { .. } => Self::from_error("which-version", &error),
            FirstError::NotSupported { .. } => Self::from_error("not-supported", &error),
            other => Self::from_error("firmware", &other),
        }
    }
}

impl From<FlashError> for Problem {
    fn from(error: FlashError) -> Self {
        match error {
            FlashError::Client(error) => error.into(),
            FlashError::Label(_) => Self::from_error("label", &error),
            _ => Self::from_error("firmware", &error),
        }
    }
}

fn folder<R: Runtime>(app: &AppHandle<R>, name: &str) -> Answer<PathBuf> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|_| Problem::new("file", "This user has no folder for the app's files."))?;
    Ok(base.join("router").join(name))
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Versions {
    now: String,
    newest: String,
    update: bool,
}

/// Asks OpenWrt which version is the newest. Changes nothing.
#[tauri::command]
pub async fn router_firmware_look<R: Runtime>(app: AppHandle<R>) -> Answer<Versions> {
    work(move || {
        let now = app.state::<Routers>().connect()?.1.board.version;
        let newest = Mirror::openwrt()?.latest()?;
        Ok(Versions { update: newer(&newest, &now), now, newest })
    })
    .await
}

/// Whether `a` is a newer version than `b`. A test version counts as older than
/// the release it leads to.
fn newer(a: &str, b: &str) -> bool {
    let key = |version: &str| {
        let (numbers, test) = version.split_once('-').map_or((version, false), |(v, _)| (v, true));
        let numbers: Vec<u32> = numbers.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        (numbers, !test)
    };
    // The newest snapshot is ahead of every release.
    b != "SNAPSHOT" && key(a) > key(b)
}

/// An update that passed every check on this PC, waiting for the person.
pub(super) struct Prepared {
    plan: FlashPlan,
    owner: Client,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "UpdateReady"))]
pub struct Ready {
    version: String,
    model: String,
    /// What the label under the router says, if the person has to type it.
    label: Option<String>,
}

/// Downloads and checks an update. Nothing is sent to the router yet. It needs
/// the main password, because this PC's own login may not install firmware.
#[tauri::command]
pub async fn router_firmware_prepare<R: Runtime>(
    app: AppHandle<R>,
    password: String,
    progress: Channel<u64>,
) -> Answer<Ready> {
    let password = Zeroizing::new(password);
    work(move || {
        let routers = app.state::<Routers>();
        *lock(&routers.update) = None;
        let owner = routers.pairing()?.owner(&password)?;
        let router = identify(&owner)?;

        let mirror = Mirror::openwrt()?;
        let key = TrustedKey::openwrt().map_err(ReleaseError::from)?;
        let release = mirror.release(&mirror.latest()?, &router.target, &key)?;
        let build = release.build_for(&router)?;
        let image = build.update_image(&router)?;
        let to = folder(&app, "firmware")?;
        let path = mirror.download(&release, &image.name, &to, &mut |bytes| {
            let share = bytes.saturating_mul(100) / image.size.max(1);
            // The screen may have closed. The download goes on.
            let _ = progress.send(share.min(100));
        })?;
        let image = VerifiedImage::check(&path, &build, &router)?;
        let plan = FlashPlan::new(image, Direction::Forward)?;
        let ready = Ready {
            version: release.version.clone(),
            model: router.model,
            label: plan.label_example(),
        };
        *lock(&routers.update) = Some(Prepared { plan, owner });
        Ok(ready)
    })
    .await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "UpdateStep"))]
pub enum Now {
    SavingBackup,
    Sending,
    RouterIsChecking,
    Writing,
    Restarting,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Updated {
    /// Whether Hüter's package put itself back.
    agent_is_back: bool,
    backup: PathBuf,
    router: Router,
}

/// Installs the prepared update. `label` is what the person typed from the label
/// under the router. From the step "writing" on, the router must keep its power.
#[tauri::command]
pub async fn router_firmware_install<R: Runtime>(
    app: AppHandle<R>,
    label: String,
    progress: Channel<Now>,
) -> Answer<Updated> {
    work(move || {
        let routers = app.state::<Routers>();
        let done = routers.change(|| {
            let Prepared { plan, owner } = lock(&routers.update)
                .take()
                .ok_or_else(|| Problem::new("firmware", "Download the update first."))?;
            let confirmed = match plan.confirm(&label) {
                Ok(confirmed) => confirmed,
                Err((plan, why)) => {
                    // The person may try again.
                    *lock(&routers.update) = Some(Prepared { plan: *plan, owner });
                    return Err(Problem::from_error("label", &why));
                }
            };
            Ok(confirmed.run(&owner, &folder(&app, "backups")?, &mut |step| {
                let _ = progress.send(match step {
                    Step::SavingBackup => Now::SavingBackup,
                    Step::Sending => Now::Sending,
                    Step::RouterIsChecking => Now::RouterIsChecking,
                    Step::Writing => Now::Writing,
                    Step::Restarting => Now::Restarting,
                });
            })?)
        })?;
        Ok(Updated {
            agent_is_back: done.agent_is_back,
            backup: done.backup,
            router: overview(&app)?,
        })
    })
    .await
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct FirstImage {
    model: String,
    version: String,
    file: String,
}

/// Finds, downloads and checks OpenWrt for a router with its maker's software,
/// by the model on its label. The router isn't touched.
#[tauri::command]
pub async fn router_first_find<R: Runtime>(
    app: AppHandle<R>,
    label: String,
    progress: Channel<u64>,
) -> Answer<FirstImage> {
    work(move || {
        let routers = app.state::<Routers>();
        *lock(&routers.first) = None;
        let mirror = Mirror::openwrt()?;
        let version = mirror.latest()?;
        let to = folder(&app, "firmware")?;
        let image = find_first(&mirror, &version, label.trim(), &to, &mut |bytes| {
            let _ = progress.send(bytes);
        })?;
        let found = FirstImage {
            model: image.titles.first().map(ToString::to_string).unwrap_or_default(),
            version,
            file: image.file.name.clone(),
        };
        *lock(&routers.first) = Some(image);
        Ok(found)
    })
    .await
}

/// Saves the checked first image where the person says.
#[tauri::command]
pub async fn router_first_save<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
) -> Answer<bool> {
    let file = lock(&app.state::<Routers>().first).as_ref().map(|i| i.file.name.clone());
    let Some(name) = file else { return Ok(false) };
    let picked = dialog(&window)
        .set_title("Save the checked file for your router")
        .set_file_name(name)
        .save_file()
        .await;
    let Some(picked) = picked else { return Ok(false) };
    work(move || {
        let routers = app.state::<Routers>();
        let first = lock(&routers.first);
        let Some(image) = &*first else { return Ok(false) };
        let copy = || -> std::io::Result<()> {
            let mut to = std::fs::File::create(picked.path())?;
            std::io::copy(&mut image.file.reader()?, &mut to)?;
            to.sync_all()
        };
        copy().map_err(|error| Problem::from_error("file", &error))?;
        Ok(true)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{Problem, SourceError, newer};

    #[test]
    fn a_broken_off_download_is_said_in_plain_words() {
        let error = SourceError::Interrupted(std::io::Error::other("error decoding response body"));
        let problem = Problem::from(error);
        assert_eq!(problem.code, "offline");
        assert!(problem.text.contains("broke off"), "{}", problem.text);
        assert!(!problem.text.contains("decoding"), "{}", problem.text);
    }

    #[test]
    fn compares_versions_as_numbers() {
        for (a, b) in [
            ("25.12.10", "25.12.9"),
            ("26.6.0", "25.12.7"),
            ("25.12.0", "25.12.0-rc3"),
            ("25.12.1", "25.12"),
        ] {
            assert!(newer(a, b), "{a} {b}");
            assert!(!newer(b, a), "{b} {a}");
        }
        assert!(!newer("25.12.7", "25.12.7"));
        assert!(!newer("25.12.7", "SNAPSHOT"));
    }
}

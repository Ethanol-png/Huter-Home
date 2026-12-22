//! Installing firmware on a router that runs OpenWrt.
//!
//! The order is fixed by the types: a [`VerifiedImage`] becomes a
//! [`FlashPlan`], the person confirms the exact model from the label, and only
//! a [`ConfirmedFlash`] can be started. Everything up to the last step leaves
//! the router as it is.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;
use time::OffsetDateTime;

use crate::claim::{identify, wait_for_agent};
use crate::client::{Client, ClientError, Output};
use crate::device::{LabelError, RouterIdentity, check_label};
use crate::firmware::VerifiedImage;

const IMAGE_PATH: &str = "/tmp/firmware.bin";
/// Writing takes most routers two or three minutes.
const COMES_BACK_WITHIN: Duration = Duration::from_secs(10 * 60);
/// How long a router that answered "install" with an error gets to restart
/// after all.
const STARTS_WITHIN: Duration = Duration::from_secs(90);

#[derive(Debug, thiserror::Error)]
pub enum FlashError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error(transparent)]
    Label(#[from] LabelError),
    #[error("the router runs {now}, which is newer than {image}")]
    WouldGoBack { now: String, image: String },
    #[error("this is not the router the image was checked for")]
    OtherRouter,
    #[error("the backup can't be saved on this PC: {0}")]
    Backup(#[source] std::io::Error),
    #[error("the image arrived damaged; nothing was changed")]
    DamagedOnTheWay,
    #[error("the router refused the image; nothing was changed: {0}")]
    Refused(String),
    #[error("the router did not come back within {} minutes", COMES_BACK_WITHIN.as_secs() / 60)]
    DidNotComeBack { backup: PathBuf },
    #[error("the router came back with {found} instead of {wanted}")]
    WrongVersion { wanted: String, found: String, backup: PathBuf },
}

/// Whether an older version may be installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    /// "Go back" after a bad update. Known security holes may come back too.
    AlsoBack,
}

/// A checked image and the router it is for, waiting for the person.
#[derive(Debug)]
pub struct FlashPlan {
    image: VerifiedImage,
    asks_for_label: bool,
}

impl FlashPlan {
    pub fn new(image: VerifiedImage, direction: Direction) -> Result<Self, FlashError> {
        let older = version_key(&image.version) < version_key(&image.router.version);
        if older && direction == Direction::Forward {
            return Err(FlashError::WouldGoBack {
                now: image.router.version.clone(),
                image: image.version.clone(),
            });
        }
        // Virtual machines and PCs have no label, and one image for all.
        let asks_for_label = image.titles.iter().any(|t| t.model != image.router.target);
        Ok(Self { image, asks_for_label })
    }

    pub fn image(&self) -> &VerifiedImage {
        &self.image
    }

    /// What the person has to type from the label. `None` when any name will
    /// do because the image fits every model.
    pub fn label_example(&self) -> Option<String> {
        self.asks_for_label.then(|| self.image.titles.first().map(ToString::to_string)).flatten()
    }

    /// `typed` is the model and hardware version from the label under the
    /// router. The router's own answer already matched, so this is the second,
    /// independent look.
    pub fn confirm(self, typed: &str) -> Result<ConfirmedFlash, (Box<Self>, LabelError)> {
        if self.asks_for_label
            && let Err(e) = check_label(typed, &self.image.titles)
        {
            return Err((Box::new(self), e));
        }
        Ok(ConfirmedFlash { image: self.image })
    }
}

/// The steps of an update, for the progress display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    SavingBackup,
    Sending,
    RouterIsChecking,
    /// From here on the router must keep its power.
    Writing,
    Restarting,
}

#[derive(Debug)]
pub struct ConfirmedFlash {
    image: VerifiedImage,
}

#[derive(Debug)]
pub struct Flashed {
    pub before: RouterIdentity,
    pub now: RouterIdentity,
    /// Whether Hüter's agent put itself back. If not, install it again.
    pub agent_is_back: bool,
    /// The settings from before the update, on this PC.
    pub backup: PathBuf,
}

impl ConfirmedFlash {
    /// Runs the update and waits for the router to come back. Settings are
    /// kept.
    pub fn run(
        self,
        client: &Client,
        backups: &Path,
        progress: &mut dyn FnMut(Step),
    ) -> Result<Flashed, FlashError> {
        let image = &self.image;

        // The address could belong to another router by now.
        let before = identify(client)?;
        if before != image.router {
            return Err(FlashError::OtherRouter);
        }

        progress(Step::SavingBackup);
        let backup = save_backup(client, &before, backups)?;

        progress(Step::Sending);
        let arrived = client.upload(
            image.file.reader().map_err(ClientError::File)?,
            image.file.size,
            IMAGE_PATH,
        )?;
        if arrived != image.file.sha256 {
            return Err(FlashError::DamagedOnTheWay);
        }

        progress(Step::RouterIsChecking);
        router_agrees(client)?;

        progress(Step::Writing);
        let doubt = started(client.exec("/sbin/sysupgrade", &[IMAGE_PATH]))?;

        let patience = if doubt.is_some() { STARTS_WITHIN } else { COMES_BACK_WITHIN };
        let restarting = || progress(Step::Restarting);
        let now = match wait_for_return(client, &before, patience, restarting) {
            Return::Back(now) => now,
            // It never restarted, so the error was the answer after all.
            Return::NeverLeft => {
                return Err(doubt.map_or(FlashError::DidNotComeBack { backup }, FlashError::Client));
            }
            Return::Lost => return Err(FlashError::DidNotComeBack { backup }),
        };
        if now.version != image.version || now.revision != image.revision {
            return Err(FlashError::WrongVersion {
                wanted: image.version.clone(),
                found: now.version,
                backup,
            });
        }
        let agent_is_back = wait_for_agent(client, Duration::from_secs(60)).is_ok();
        Ok(Flashed { before, now, agent_is_back, backup })
    }
}

fn save_backup(
    client: &Client,
    router: &RouterIdentity,
    folder: &Path,
) -> Result<PathBuf, FlashError> {
    let data = client.download_backup()?;
    let now = OffsetDateTime::now_utc();
    let board: String =
        router.board.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let name = format!(
        "{board}-{}-{}-{:02}{:02}{:02}.tar.gz",
        router.version.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "-"),
        now.date(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let path = folder.join(name);
    let write = || {
        std::fs::create_dir_all(folder)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        // The backup holds the Wi-Fi password.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&path)?;
        file.write_all(&data)?;
        file.sync_all()
    };
    write().map_err(FlashError::Backup)?;
    Ok(path)
}

/// Asks the router itself, twice: the check its web page uses, and a trial run
/// of the installer.
fn router_agrees(client: &Client) -> Result<(), FlashError> {
    #[derive(Deserialize)]
    struct Verdict {
        valid: bool,
        #[serde(default)]
        tests: serde_json::Value,
    }
    let verdict: Verdict =
        client.call("system", "validate_firmware_image", json!({ "path": IMAGE_PATH }))?;
    if !verdict.valid {
        return Err(FlashError::Refused(verdict.tests.to_string()));
    }
    let trial = client.exec("/sbin/sysupgrade", &["--test", IMAGE_PATH])?;
    if trial.code != 0 {
        return Err(FlashError::Refused(last_line(&format!("{}\n{}", trial.stdout, trial.stderr))));
    }
    Ok(())
}

/// What the answer to "install" says. The router shuts its services down while
/// it answers, so the answer is often cut off or is an error although the
/// installation started. `Ok(Some(_))` is such an error: only what the router
/// does next tells.
fn started(answer: Result<Output, ClientError>) -> Result<Option<ClientError>, FlashError> {
    match answer {
        Ok(out) if out.code != 0 => Err(FlashError::Refused(last_line(&out.stderr))),
        Ok(_) | Err(ClientError::Unreadable) => Ok(None),
        // With these the call never ran.
        Err(
            e @ (ClientError::NotAllowed | ClientError::NotFound(_) | ClientError::WrongPassword),
        ) => Err(e.into()),
        Err(e) => Ok((!e.is_no_answer()).then_some(e)),
    }
}

enum Return {
    Back(RouterIdentity),
    NeverLeft,
    Lost,
}

/// `patience` is how long the router may keep answering as before.
fn wait_for_return(
    client: &Client,
    before: &RouterIdentity,
    patience: Duration,
    mut gone: impl FnMut(),
) -> Return {
    let began = Instant::now();
    let mut was_gone = false;
    while began.elapsed() < if was_gone { COMES_BACK_WITHIN } else { patience } {
        std::thread::sleep(Duration::from_secs(3));
        match identify(client) {
            // Still the old system, about to go down. Installing the same
            // version again only counts after it was away.
            Ok(now) if !was_gone && now.revision == before.revision => {}
            Ok(now) => return Return::Back(now),
            Err(_) if !was_gone => {
                was_gone = true;
                gone();
            }
            Err(_) => {}
        }
    }
    if was_gone { Return::Lost } else { Return::NeverLeft }
}

fn last_line(text: &str) -> String {
    text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no reason given").trim().to_owned()
}

/// `25.12.7` as numbers. A version Hüter can't read counts as very old, so it
/// can be replaced but never be the reason to refuse an update.
fn version_key(version: &str) -> Vec<u32> {
    version.split(['.', '-']).map_while(|p| p.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_off_answer_to_install_is_not_taken_for_a_refusal() {
        let failed = |code| ClientError::Failed { call: "file exec".to_owned(), code };
        // A timeout, or anything else from a router that is shutting down.
        assert!(matches!(started(Err(failed(7))), Ok(Some(ClientError::Failed { .. }))));
        assert!(matches!(started(Err(ClientError::Unreadable)), Ok(None)));
        assert!(started(Err(ClientError::NotAllowed)).is_err());
        let out = |code| Output { code, stdout: String::new(), stderr: "a\nno space".to_owned() };
        assert!(matches!(started(Ok(out(0))), Ok(None)));
        assert!(matches!(started(Ok(out(1))), Err(FlashError::Refused(why)) if why == "no space"));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version_key("25.12.10") > version_key("25.12.9"));
        assert!(version_key("24.10.8") < version_key("25.12.0"));
        assert!(version_key("SNAPSHOT") < version_key("19.07.1"));
    }
}

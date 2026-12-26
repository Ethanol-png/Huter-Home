//! Fetches Hüter's signed releases from GitHub and starts their installer.
//!
//! A release holds `manifest.json`, `manifest.json.minisig` and the installers
//! the manifest lists. [`Source::latest`] asks for the newest one and has
//! `hu-update` check it. [`Source::download`] fetches the installer into a new
//! folder, checks it and keeps it from being changed until [`Ready::start`].

mod key;
mod start;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hu_update::{Installed, Intent, Kind, TrustedKeys, UpdateError, VerifiedManifest, verify};
use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};
use semver::Version;
use time::OffsetDateTime;

pub use key::RELEASE_KEYS;

/// The installer a release has to list. It fetches Microsoft's WebView2 itself
/// on the rare PC that doesn't have it.
pub const INSTALLER: &str = "hueter-home-setup.exe";
const MANIFEST: &str = "manifest.json";
const SIGNATURE: &str = "manifest.json.minisig";
/// Where this repository's releases are.
const RELEASES: &str = "https://github.com/Ethanol-png/Huter-Home/releases";
/// A manifest or a signature is a few kilobytes.
const MOST_TEXT: u64 = 1024 * 1024;
/// Far more than an installer is, and little enough not to fill a disk.
const MOST_INSTALLER: u64 = 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error("this copy of Hüter has no release key yet, so it can't check a download")]
    NoKey,
    #[error("GitHub can't be reached. Check the internet connection and try again")]
    Offline,
    #[error("no release of Hüter has been published yet")]
    NotPublished,
    #[error("the release was refused: {0}")]
    Refused(#[from] UpdateError),
    #[error("the release has no installer this version knows")]
    NoInstaller,
    #[error("the file can't be saved. Check that there is room on the disk")]
    Disk(#[source] io::Error),
    #[error("stopped")]
    Stopped,
    #[error("Windows didn't start the installer")]
    NotStarted,
}

/// Where releases come from, and who may sign them.
pub struct Source {
    base: String,
    keys: TrustedKeys,
    client: Client,
}

/// A release that passed every check but that of the installer itself.
#[derive(Debug)]
pub struct Release {
    verified: VerifiedManifest,
}

impl Release {
    pub fn version(&self) -> &Version {
        &self.verified.manifest().version
    }

    /// How large the installer is, in bytes.
    pub fn size(&self) -> u64 {
        self.verified.manifest().files.iter().find(|f| f.name == INSTALLER).map_or(0, |f| f.size)
    }
}

impl Source {
    /// This repository's releases, checked with the built-in keys.
    pub fn github() -> Result<Self, Trouble> {
        if RELEASE_KEYS.is_empty() {
            return Err(Trouble::NoKey);
        }
        Self::new(RELEASES.to_owned(), TrustedKeys::new(RELEASE_KEYS.iter().copied())?, true)
    }

    fn new(base: String, keys: TrustedKeys, https_only: bool) -> Result<Self, Trouble> {
        let client = Client::builder()
            .https_only(https_only)
            .user_agent("Hueter-Home")
            // For each connect and each read, not for the whole download.
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| Trouble::Offline)?;
        Ok(Self { base, keys, client })
    }

    /// The newest release, if it is newer than `installed`.
    pub fn latest(
        &self,
        installed: &Version,
        now: OffsetDateTime,
    ) -> Result<Option<Release>, Trouble> {
        let folder = format!("{}/latest/download", self.base);
        let manifest = self.text(&format!("{folder}/{MANIFEST}"))?;
        let signature = self.text(&format!("{folder}/{SIGNATURE}"))?;
        let signature = String::from_utf8(signature).map_err(|_| UpdateError::BadSignature)?;
        let installed =
            Installed { kind: Kind::App, channel: "stable".to_owned(), version: installed.clone() };
        match verify(&manifest, &signature, &self.keys, &installed, &Intent::Update, now) {
            Ok(verified) => {
                let installer = verified.manifest().files.iter().find(|f| f.name == INSTALLER);
                match installer {
                    Some(file) if file.size <= MOST_INSTALLER => Ok(Some(Release { verified })),
                    _ => Err(Trouble::NoInstaller),
                }
            }
            Err(UpdateError::NotNewer { .. }) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Downloads the installer into a new folder inside `into`. `progress` gets
    /// the bytes so far and the bytes in all.
    pub fn download(
        &self,
        release: &Release,
        into: &Path,
        stop: &AtomicBool,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<Ready, Trouble> {
        fs::create_dir_all(into).map_err(Trouble::Disk)?;
        // Removed again, with what is in it, unless the download is good.
        let folder = tempfile::Builder::new().prefix("update-").tempdir_in(into);
        let folder = folder.map_err(Trouble::Disk)?;
        let path = folder.path().join(INSTALLER);

        let url = format!("{}/download/v{}/{INSTALLER}", self.base, release.version());
        let mut from = self.get(&url)?;
        let size = release.size();
        // Closed again before the check: Windows won't let `hold` open a file
        // that still has a writer.
        let mut to =
            OpenOptions::new().write(true).create_new(true).open(&path).map_err(Trouble::Disk)?;
        let mut buffer = vec![0; 64 * 1024];
        let mut done = 0u64;
        while done <= size {
            if stop.load(Ordering::Acquire) {
                return Err(Trouble::Stopped);
            }
            let read = match from.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(Trouble::Offline),
            };
            to.write_all(&buffer[..read]).map_err(Trouble::Disk)?;
            done += read as u64;
            progress(done.min(size), size);
        }
        to.sync_all().map_err(Trouble::Disk)?;
        drop(to);

        // What is checked is what is on the disk, read through the handle that
        // stays open until the installer has started.
        let mut held = hold(&path).map_err(Trouble::Disk)?;
        release.verified.check_file(INSTALLER, &mut held)?;
        held.rewind().map_err(Trouble::Disk)?;
        let _ = folder.keep();
        Ok(Ready { path, _held: held })
    }

    fn get(&self, url: &str) -> Result<Response, Trouble> {
        let response = self.client.get(url).send().map_err(|_| Trouble::Offline)?;
        match response.status() {
            StatusCode::OK => Ok(response),
            StatusCode::NOT_FOUND => Err(Trouble::NotPublished),
            _ => Err(Trouble::Offline),
        }
    }

    fn text(&self, url: &str) -> Result<Vec<u8>, Trouble> {
        let mut content = Vec::new();
        let read = self.get(url)?.take(MOST_TEXT + 1).read_to_end(&mut content);
        read.map_err(|_| Trouble::Offline)?;
        Ok(content)
    }
}

/// A downloaded installer that passed the check.
#[derive(Debug)]
pub struct Ready {
    path: PathBuf,
    /// On Windows nobody can change or replace the file while this is open.
    _held: File,
}

impl Ready {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Starts the installer. Windows asks for an administrator first. It shows
    /// its progress and opens Hüter when it is done.
    pub fn start(self, how: How) -> Result<(), Trouble> {
        start::installer(&self.path, how.arguments())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The person sees the installer's pages and chooses.
    Fresh,
    /// Over the installed Hüter, keeping its settings.
    Update,
}

impl How {
    fn arguments(self) -> &'static str {
        match self {
            Self::Fresh => "",
            // Progress only, keep what is there, open Hüter afterwards.
            Self::Update => "/P /UPDATE /R",
        }
    }
}

/// Removes installers of earlier downloads. One that is still running can't be
/// removed yet and is left for next time.
pub fn clear(into: &Path) {
    let Ok(entries) = fs::read_dir(into) else { return };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with("update-");
        // `file_type` doesn't follow links.
        if ours && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Opens a file for reading so that others may read it but not write, rename or
/// delete it.
fn hold(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_SHARE_READ: u32 = 1;
        options.share_mode(FILE_SHARE_READ);
    }
    options.open(path)
}

#[cfg(test)]
mod tests;

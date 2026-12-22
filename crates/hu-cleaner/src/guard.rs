//! The checks between "looks like junk" and "gets moved".
//!
//! [`Guard::check`] runs when the preview is made and again right before a file
//! moves. After that, [`crate::os::Claimed`] holds the file open and compares
//! its real location with the checked one, so swapping a folder for a link in
//! between doesn't help an attacker.

use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::browsers;
use crate::locations::Locations;
use crate::os;
use crate::rules::Rule;

/// The file at the top of every encrypted drive and backup, from
/// `docs/formats/drive-v1.md`.
const DRIVE_HEADER: &str = "header.huter";

/// Why a file was left alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "why", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub enum SkipReason {
    #[error("no cleaning rule covers it")]
    NotAllowed,
    #[error("it's on the never-touch list")]
    Protected,
    #[error("it's a link to somewhere else")]
    Link,
    #[error("it's stored in the cloud, not on this PC")]
    CloudOnly,
    #[error("a program is using it")]
    InUse,
    #[error("the browser is open")]
    BrowserRunning,
    #[error("it changed after the preview")]
    Changed,
    #[error("no other copy is left with the same content")]
    LastCopy,
    #[error("it's already gone")]
    Gone,
    #[error("it needs administrator rights")]
    NeedsAdmin,
    #[error("there isn't enough free space to keep it for undo")]
    NotEnoughSpace,
    #[error("a file with that name is already there")]
    NameTaken,
    #[error("it couldn't be moved: {message}")]
    Failed { message: String },
}

impl From<io::Error> for SkipReason {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::Gone,
            io::ErrorKind::AlreadyExists => Self::NameTaken,
            io::ErrorKind::StorageFull => Self::NotEnoughSpace,
            _ if os::means_in_use(&error) => Self::InUse,
            io::ErrorKind::PermissionDenied => Self::NeedsAdmin,
            _ => Self::Failed { message: error.to_string() },
        }
    }
}

/// What a file looked like when it was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    pub bytes: u64,
    pub modified: SystemTime,
}

impl Fingerprint {
    pub(crate) fn of(metadata: &Metadata) -> io::Result<Self> {
        Ok(Self { bytes: metadata.len(), modified: metadata.modified()? })
    }
}

/// A file that passed every check.
#[derive(Clone, Debug)]
pub struct CheckedFile {
    path: PathBuf,
    fingerprint: Fingerprint,
}

impl CheckedFile {
    /// A file inside the holding area, whose path Hüter made itself.
    pub(crate) fn held(path: PathBuf, fingerprint: Fingerprint) -> Self {
        Self { path, fingerprint }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }
}

/// A rule's folder, with links ruled out.
#[derive(Clone, Debug)]
pub struct CheckedFolder(PathBuf);

impl CheckedFolder {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct Guard {
    /// Off limits for every rule and for files the user picked.
    protected: Vec<PathBuf>,
    /// The user's own folders, off limits for every rule.
    personal: Vec<PathBuf>,
    /// Off limits for files the user picked, on top of `protected`. The junk
    /// rules have narrow, named exceptions in here.
    system: Vec<PathBuf>,
    /// Where the user's apps keep their files.
    app_data: Vec<PathBuf>,
}

impl Guard {
    /// `own` lists Hüter's own folders, such as the holding area.
    pub fn new(locations: &Locations, own: &[&Path]) -> Self {
        let mut protected: Vec<PathBuf> = own.iter().map(|path| path.to_path_buf()).collect();
        protected.extend(locations.program_files.iter().cloned());
        let mut system = Vec::new();
        if let Some(windows) = &locations.windows {
            protected.extend(
                [
                    "System32",
                    "SysWOW64",
                    "SysArm32",
                    "WinSxS",
                    "servicing",
                    "Installer",
                    "assembly",
                    "Microsoft.NET",
                    "SystemApps",
                    "Boot",
                    "Fonts",
                    "INF",
                ]
                .iter()
                .map(|name| windows.join(name)),
            );
            system.push(windows.clone());
        }
        system.extend(locations.program_data.clone());
        system.extend(locations.local_app_data.clone());
        system.extend(locations.roaming_app_data.clone());
        let resolve = |paths: Vec<PathBuf>| {
            paths.into_iter().map(|path| fs::canonicalize(&path).unwrap_or(path)).collect()
        };
        Self {
            protected: resolve(protected),
            personal: resolve(locations.personal.clone()),
            system: resolve(system),
            app_data: resolve(locations.app_data()),
        }
    }

    /// The rule's folder, or `None` if this PC doesn't have it.
    pub fn folder(&self, rule: &Rule) -> Result<Option<CheckedFolder>, SkipReason> {
        if !is_plain(&rule.below) {
            return Err(SkipReason::NotAllowed);
        }
        // The base comes from Windows and may be redirected to another drive.
        // Everything below it must be a real folder.
        let mut path = match fs::canonicalize(&rule.base) {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        for part in &rule.below {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(found) if os::is_link(&found) => return Err(SkipReason::Link),
                Ok(found) if found.is_dir() => {}
                Ok(_) => return Err(SkipReason::NotAllowed),
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.into()),
            }
        }
        if self.is_off_limits_for_rules(&path) {
            return Err(SkipReason::Protected);
        }
        Ok(Some(CheckedFolder(path)))
    }

    /// Checks one file against the rule that wants it.
    pub fn check(
        &self,
        rule: &Rule,
        folder: &CheckedFolder,
        path: &Path,
    ) -> Result<CheckedFile, SkipReason> {
        let below = path.strip_prefix(&folder.0).map_err(|_| SkipReason::NotAllowed)?;
        if !is_plain(below) || !rule.matcher.accepts(below) {
            return Err(SkipReason::NotAllowed);
        }
        if self.is_off_limits_for_rules(path) || has_protected_name(path) {
            return Err(SkipReason::Protected);
        }
        only_real_folders_between(folder, below)?;
        checked_file(path.to_owned())
    }

    /// Checks a file the user chose themselves: a duplicate or a large file.
    pub fn check_picked(&self, path: &Path) -> Result<CheckedFile, SkipReason> {
        if !path.is_absolute() || !is_plain_after_root(path) {
            return Err(SkipReason::NotAllowed);
        }
        // Look at the entry itself first: resolving would follow a link.
        checked_file(path.to_owned())?;
        let path = fs::canonicalize(path)?;
        let off_limits = self.is_protected(&path)
            || has_protected_name(&path)
            || path.ancestors().skip(1).any(is_encrypted_drive)
            || self.system.iter().any(|folder| is_within(&path, folder));
        if off_limits {
            return Err(SkipReason::Protected);
        }
        checked_file(path)
    }

    /// Checks a folder that an uninstalled app left behind. Such folders lie
    /// below the user's own app data, next to those of every other app, so the
    /// shared ones are refused by name.
    pub fn check_left_behind(&self, folder: &Path) -> Result<CheckedFolder, SkipReason> {
        if !folder.is_absolute() || !is_plain_after_root(folder) {
            return Err(SkipReason::NotAllowed);
        }
        let found = fs::symlink_metadata(folder)?;
        if os::is_link(&found) {
            return Err(SkipReason::Link);
        }
        if !found.is_dir() {
            return Err(SkipReason::NotAllowed);
        }
        let path = fs::canonicalize(folder)?;
        let below = self
            .app_data
            .iter()
            .find_map(|base| below(&path, base))
            .filter(|below| !below.is_empty())
            .ok_or(SkipReason::NotAllowed)?;
        let shared = |name: &str, list: &[&str]| list.iter().any(|s| s.eq_ignore_ascii_case(name));
        let is_shared = shared(&below[0], SHARED_WITH_EVERYTHING_BELOW)
            || (below.len() == 1 && shared(&below[0], SHARED));
        let holds_others =
            self.protected.iter().chain(&self.personal).any(|other| is_within(other, &path));
        if is_shared || holds_others || self.is_off_limits_for_rules(&path) {
            return Err(SkipReason::Protected);
        }
        Ok(CheckedFolder(path))
    }

    /// Checks one file of a folder that [`Self::check_left_behind`] accepted.
    pub(crate) fn check_file_left_behind(
        &self,
        folder: &CheckedFolder,
        path: &Path,
    ) -> Result<CheckedFile, SkipReason> {
        let below = path.strip_prefix(&folder.0).map_err(|_| SkipReason::NotAllowed)?;
        if !is_plain(below) {
            return Err(SkipReason::NotAllowed);
        }
        if has_protected_name(path) {
            return Err(SkipReason::Protected);
        }
        only_real_folders_between(folder, below)?;
        checked_file(path.to_owned())
    }

    /// Whether a scan of the user's files should stay out of this folder.
    pub fn is_system_folder(&self, path: &Path) -> bool {
        self.is_protected(path) || self.system.iter().any(|folder| is_within(path, folder))
    }

    /// Whether a search for duplicates should stay out of this folder.
    pub fn is_not_for_users(&self, path: &Path) -> bool {
        self.is_system_folder(path) || is_encrypted_drive(path)
    }

    fn is_off_limits_for_rules(&self, path: &Path) -> bool {
        self.is_protected(path) || self.personal.iter().any(|folder| is_within(path, folder))
    }

    fn is_protected(&self, path: &Path) -> bool {
        self.protected.iter().any(|folder| is_within(path, folder))
    }
}

/// Folders in the user's app data that Windows and many apps share. Nothing
/// below them belongs to one app alone.
const SHARED_WITH_EVERYTHING_BELOW: &[&str] = &[
    "Microsoft",
    "Windows",
    "Packages",
    "Temp",
    "ConnectedDevicesPlatform",
    "VirtualStore",
    "Application Data",
    "History",
    "Temporary Internet Files",
];

/// Only shared themselves. Each folder inside belongs to one app.
const SHARED: &[&str] =
    &["Programs", "CrashDumps", "D3DSCache", "Comms", "Publishers", "Package Cache", "cache"];

/// The names between `base` and `path`, or `None` if `path` lies elsewhere.
fn below(path: &Path, base: &Path) -> Option<Vec<String>> {
    is_within(path, base).then(|| {
        path.components()
            .skip(base.components().count())
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect()
    })
}

fn only_real_folders_between(folder: &CheckedFolder, below: &Path) -> Result<(), SkipReason> {
    let mut parent = folder.0.clone();
    for part in below.parent().into_iter().flatten() {
        parent.push(part);
        let found = fs::symlink_metadata(&parent)?;
        if os::is_link(&found) || !found.is_dir() {
            return Err(SkipReason::Link);
        }
    }
    Ok(())
}

pub(crate) fn checked_file(path: PathBuf) -> Result<CheckedFile, SkipReason> {
    let found = fs::symlink_metadata(&path)?;
    if os::is_cloud_only(&found) {
        return Err(SkipReason::CloudOnly);
    }
    if os::is_link(&found) {
        return Err(SkipReason::Link);
    }
    if !found.is_file() {
        return Err(SkipReason::NotAllowed);
    }
    Ok(CheckedFile { fingerprint: Fingerprint::of(&found)?, path })
}

/// The files in there have meaningless names. Without one of them, the person
/// loses whatever it held.
fn is_encrypted_drive(folder: &Path) -> bool {
    folder.join(DRIVE_HEADER).exists()
}

fn has_protected_name(path: &Path) -> bool {
    path.file_name().and_then(OsStr::to_str).is_some_and(|name| {
        browsers::NEVER_TOUCH.iter().any(|known| known.eq_ignore_ascii_case(name))
    })
}

/// Only ordinary names: no `..`, no drive, no root and, on Windows, no colon
/// (which would address a hidden stream) and no trailing dot or space (which
/// Windows drops, so the name would point at a different file).
fn is_plain(path: &Path) -> bool {
    path.components().all(|part| match part {
        Component::Normal(name) => is_plain_name(name),
        _ => false,
    })
}

fn is_plain_after_root(path: &Path) -> bool {
    path.components().all(|part| match part {
        Component::Prefix(_) | Component::RootDir => true,
        Component::Normal(name) => is_plain_name(name),
        Component::CurDir | Component::ParentDir => false,
    })
}

#[cfg(windows)]
fn is_plain_name(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    !name.contains([':', '/', '\\', '*', '?', '"', '<', '>', '|']) && !name.ends_with(['.', ' '])
}

#[cfg(not(windows))]
fn is_plain_name(_: &OsStr) -> bool {
    true
}

/// Whether `path` is `folder` or lies below it. Ignores case where the usual
/// file system does.
pub(crate) fn is_within(path: &Path, folder: &Path) -> bool {
    let mut path = path.components();
    folder.components().all(|part| path.next().is_some_and(|own| same_part(own, part)))
}

fn same_part(a: Component<'_>, b: Component<'_>) -> bool {
    a == b
        || (cfg!(any(windows, target_os = "macos"))
            && a.as_os_str().to_string_lossy().to_lowercase()
                == b.as_os_str().to_string_lossy().to_lowercase())
}

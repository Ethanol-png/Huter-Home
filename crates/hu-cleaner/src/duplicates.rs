//! Finds files with the same content.
//!
//! Hüter never picks a copy for the user. It marks the one that looks like the
//! original, shows every path, and refuses to remove the last copy.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::guard::{CheckedFile, Fingerprint, Guard, SkipReason, is_within};
use crate::holding::{HoldingArea, Moved, Reason};
use crate::map::without_nested;
use crate::os;
use crate::path_serde;
use crate::picked;
use crate::run::{Control, Progress};
use crate::walk;

#[derive(Clone, Debug)]
pub struct Options {
    /// Smaller files aren't worth the user's time.
    pub min_bytes: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self { min_bytes: 100 * 1024 }
    }
}

/// Folders whose files repeat on purpose. Removing copies here breaks things.
const REPEATS_ON_PURPOSE: &[&str] =
    &[".git", ".hg", ".svn", "node_modules", "$RECYCLE.BIN", "System Volume Information"];

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DuplicateCopy"))]
pub struct Copy {
    #[serde(serialize_with = "path_serde::display")]
    pub path: PathBuf,
    /// Seconds since 1970, UTC.
    pub modified: u64,
    /// Looks like the one to keep. Only a hint: nothing is ticked.
    pub likely_original: bool,
    #[serde(skip)]
    fingerprint: Option<Fingerprint>,
}

/// Files with the same content.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "DuplicateSet"))]
pub struct Set {
    pub bytes_each: u64,
    pub copies: Vec<Copy>,
    #[serde(skip)]
    hash: Option<blake3::Hash>,
}

impl Set {
    /// Space that would be free if one copy stayed.
    pub fn bytes_spare(&self) -> u64 {
        self.bytes_each * (self.copies.len() as u64 - 1)
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Duplicates {
    /// Most spare space first.
    pub sets: Vec<Set>,
    pub unreadable_folders: u64,
    pub stopped: bool,
}

/// Compares the files below `folders` by content. Reads only.
pub fn find(
    folders: &[PathBuf],
    personal: &[PathBuf],
    options: &Options,
    guard: &Guard,
    control: &Control<'_>,
) -> Duplicates {
    let mut unreadable_folders = 0;
    let mut by_size: HashMap<u64, Vec<(PathBuf, Fingerprint)>> = HashMap::new();
    for folder in without_nested(folders) {
        let enter = |path: &Path| {
            let repeats = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| REPEATS_ON_PURPOSE.contains(&name));
            !repeats && !guard.is_system_folder(path)
        };
        unreadable_folders += walk::files(&folder, control, &enter, &mut |path, metadata| {
            // Reading a cloud-only file would download it.
            if metadata.len() >= options.min_bytes.max(1)
                && !os::is_cloud_only(metadata)
                && let Ok(print) = Fingerprint::of(metadata)
            {
                by_size.entry(print.bytes).or_default().push((path, print));
            }
        });
    }
    by_size.retain(|_, files| files.len() > 1);

    let mut progress = Progress {
        total_files: Some(by_size.values().map(|files| files.len() as u64).sum()),
        total_bytes: Some(by_size.iter().map(|(size, files)| size * files.len() as u64).sum()),
        ..Progress::default()
    };
    let personal: Vec<PathBuf> =
        personal.iter().filter_map(|folder| fs::canonicalize(folder).ok()).collect();
    let mut sets = Vec::new();
    for (bytes, files) in by_size {
        let count = files.len() as u64;
        for (hash, files) in same_content(files, control) {
            sets.push(make_set(bytes, hash, files, &personal));
        }
        progress.files += count;
        progress.bytes += bytes * count;
        control.report(progress);
    }
    sets.sort_by(|a, b| {
        b.bytes_spare().cmp(&a.bytes_spare()).then_with(|| a.copies[0].path.cmp(&b.copies[0].path))
    });
    Duplicates { sets, unreadable_folders, stopped: control.stopped() }
}

/// Splits files of one size by content, cheapest comparison first.
fn same_content(
    files: Vec<(PathBuf, Fingerprint)>,
    control: &Control<'_>,
) -> Vec<(blake3::Hash, Vec<(PathBuf, Fingerprint)>)> {
    // Two names for one file (hard links) aren't copies: removing one frees
    // nothing.
    let mut identities = HashSet::new();
    let mut by_start: BTreeMap<[u8; 32], Vec<(PathBuf, Fingerprint)>> = BTreeMap::new();
    for (path, print) in files {
        let is_new = os::file_identity(&path).is_ok_and(|identity| identities.insert(identity));
        if is_new && let Ok(hash) = hash_start(&path) {
            by_start.entry(*hash.as_bytes()).or_default().push((path, print));
        }
    }
    let mut by_content: BTreeMap<[u8; 32], Vec<(PathBuf, Fingerprint)>> = BTreeMap::new();
    for (path, print) in by_start.into_values().filter(|files| files.len() > 1).flatten() {
        if let Ok(Some(hash)) = hash_all(&path, control) {
            by_content.entry(*hash.as_bytes()).or_default().push((path, print));
        }
    }
    by_content
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(hash, files)| (hash.into(), files))
        .collect()
}

fn make_set(
    bytes_each: u64,
    hash: blake3::Hash,
    mut files: Vec<(PathBuf, Fingerprint)>,
    personal: &[PathBuf],
) -> Set {
    // The likely original comes first: in the user's own folders if there is
    // one there, and the oldest among those.
    files.sort_by_key(|(path, print)| {
        let is_personal = personal.iter().any(|folder| is_within(path, folder));
        (!is_personal, print.modified, path.clone())
    });
    Set {
        bytes_each,
        hash: Some(hash),
        copies: files
            .into_iter()
            .enumerate()
            .map(|(index, (path, print))| Copy {
                path,
                modified: print
                    .modified
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
                likely_original: index == 0,
                fingerprint: Some(print),
            })
            .collect(),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    #[error("at least one copy has to stay")]
    NothingLeft,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Moves the chosen copies to the holding area, all in one batch. Each choice
/// is a set with indexes into its [`Set::copies`].
///
/// Right before a copy moves, another one that stays is read again in full and
/// must still have the same content. So must the copy itself.
pub fn remove(
    choices: &[(&Set, &BTreeSet<usize>)],
    guard: &Guard,
    holding: &HoldingArea,
    control: &Control<'_>,
    now: SystemTime,
) -> Result<Moved, RemoveError> {
    let takes_all = |(set, chosen): &(&Set, &BTreeSet<usize>)| {
        (0..set.copies.len()).all(|i| chosen.contains(&i))
    };
    if choices.iter().any(takes_all) {
        return Err(RemoveError::NothingLeft);
    }
    let going: Vec<(usize, &Copy)> = choices
        .iter()
        .enumerate()
        .flat_map(|(choice, (set, chosen))| {
            chosen.iter().filter_map(move |index| Some((choice, set.copies.get(*index)?)))
        })
        .collect();
    let has_content = |path: &Path, set: &Set| matches!(hash_all(path, control), Ok(Some(hash)) if Some(hash) == set.hash);
    let recheck = |unit: usize, path: &Path| -> Result<CheckedFile, SkipReason> {
        let (choice, copy) = going[unit];
        let (set, chosen) = choices[choice];
        let mut staying =
            set.copies.iter().enumerate().filter(|(index, _)| !chosen.contains(index));
        if !staying.any(|(_, copy)| has_content(&copy.path, set)) {
            return Err(SkipReason::LastCopy);
        }
        let checked = guard.check_picked(path)?;
        if Some(checked.fingerprint()) != copy.fingerprint || !has_content(path, set) {
            return Err(SkipReason::Changed);
        }
        Ok(checked)
    };
    let units = picked::units(going.iter().map(|(_, copy)| copy.path.clone()), "duplicate");
    Ok(holding.hold(Reason::Duplicates, &units, &recheck, control, now)?)
}

const START: u64 = 64 * 1024;

fn hash_start(path: &Path) -> io::Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(File::open(path)?.take(START))?;
    Ok(hasher.finalize())
}

/// `None` if the user pressed Stop.
fn hash_all(path: &Path, control: &Control<'_>) -> io::Result<Option<blake3::Hash>> {
    let mut hasher = blake3::Hasher::new();
    let mut file = File::open(path)?;
    let mut buffer = vec![0; 1 << 20];
    loop {
        if control.stopped() {
            return Ok(None);
        }
        match file.read(&mut buffer)? {
            0 => return Ok(Some(hasher.finalize())),
            length => hasher.update(&buffer[..length]),
        };
    }
}

//! Folder lock: one folder on this PC, encrypted until it's asked for.
//!
//! Beside the folder `Papers` lies `Papers.huterlock`, an ordinary vault.
//! Locking encrypts everything into the vault, reads each copy back and only
//! then removes the original. Unlocking writes the files back as a normal
//! folder and keeps the vault, so there is always at least one complete copy.
//!
//! A small file in the vault says whether the folder is complete. Only then
//! does locking take a missing file to mean that the person removed it. After
//! an unlock or a lock that was cut short, nothing is ever removed from the
//! vault.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    Result, Vault, VaultError, VaultPath, files, local,
    vault::{Original, hash_of},
};

/// What the vault of a locked folder is called: the folder's name and this.
pub const STORE_ENDING: &str = ".huterlock";

/// Says in the vault how complete the folder is.
const STATE: &str = "folder.state";
/// The ending of a file that is still being written out.
pub(crate) const PART_ENDING: &str = ".huter-part";
/// The list of added files is saved after this many.
const SAVE_EVERY: usize = 64;

/// How a locked folder stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FolderState {
    /// Only the encrypted copy exists.
    Locked,
    /// The folder is there, with everything in it.
    Unlocked,
    /// Locking or unlocking didn't finish, so some of it is readable.
    Partial,
}

impl FolderState {
    fn word(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Unlocked => "unlocked",
            Self::Partial => "partial",
        }
    }
}

/// What is in a folder, as far as locking it goes.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Look {
    /// How many files would be encrypted.
    pub files: u64,
    /// Their total size.
    pub bytes: u64,
    /// What can't be locked, and why. While there is any, nothing is.
    pub blockers: Vec<(PathBuf, String)>,
}

/// What locking did.
#[derive(Debug, Default, Clone, Serialize)]
pub struct LockReport {
    /// Files that are now only in the vault.
    pub locked: u64,
    /// Files removed from the vault, because the person removed them.
    pub removed: u64,
    /// What is still readable in the folder, and why.
    pub left: Vec<(PathBuf, String)>,
}

/// What unlocking did.
#[derive(Debug, Default, Clone, Serialize)]
pub struct UnlockReport {
    /// Files written out.
    pub restored: u64,
    /// Files that were already there and differ. They were kept as they are.
    pub kept: u64,
    /// Files that couldn't be written out, and why. The vault still has them.
    pub failed: Vec<(String, String)>,
}

/// Where the vault of `folder` goes.
pub fn store_for(folder: &Path) -> Option<PathBuf> {
    let mut name = folder.file_name()?.to_os_string();
    name.push(STORE_ENDING);
    Some(folder.with_file_name(name))
}

/// The folder that the vault at `store` locks.
pub fn folder_for(store: &Path) -> Option<PathBuf> {
    let name = store.file_name()?.to_str()?;
    let folder = name.strip_suffix(STORE_ENDING).filter(|n| !matches!(*n, "" | "." | ".."))?;
    Some(store.with_file_name(folder))
}

/// The vaults of locked folders directly in `dir`, sorted.
pub fn stores_in(dir: &Path) -> Vec<PathBuf> {
    local::read_dir_or_empty(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|path| folder_for(path).is_some() && Vault::inspect(path).is_ok())
        .collect()
}

/// How the folder of the vault at `store` stands. What can't be told counts as
/// partial, which never removes anything.
pub fn state(store: &Path) -> FolderState {
    let word = files::read_limited(&store.join(STATE), 32).unwrap_or_default();
    let there = folder_for(store).is_some_and(|folder| folder.is_dir());
    match word.as_slice() {
        b"locked" if !there => FolderState::Locked,
        b"unlocked" if there => FolderState::Unlocked,
        _ => FolderState::Partial,
    }
}

/// Whether something else has taken the folder's place while it was locked: a
/// link, a file, or a folder with things in it. Locking it would put them in
/// place of the vault's own.
fn stranger(store: &Path, folder: &Path) -> Result<bool> {
    let Ok(meta) = fs::symlink_metadata(folder) else { return Ok(false) };
    if !meta.is_dir() {
        return Ok(true);
    }
    let locked = files::read_limited(&store.join(STATE), 32).is_ok_and(|word| word == b"locked");
    Ok(locked && !local::read_dir_or_empty(folder)?.is_empty())
}

fn set_state(store: &Path, state: FolderState) -> Result<()> {
    files::replace(&store.join(STATE), state.word().as_bytes())?;
    Ok(())
}

/// Why `folder` mustn't be locked, if it mustn't.
pub fn refusal(folder: &Path) -> Option<&'static str> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let system: Vec<PathBuf> = if cfg!(windows) {
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
            "APPDATA",
            "LOCALAPPDATA",
        ]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect()
    } else {
        ["/bin", "/boot", "/dev", "/etc", "/lib", "/proc", "/sbin", "/sys", "/usr"]
            .iter()
            .chain(&["/Applications", "/Library", "/System"])
            .map(PathBuf::from)
            .collect()
    };
    let own = std::env::current_exe().ok();
    let places = Places { home: home.map(PathBuf::from), system, temp: std::env::temp_dir(), own };
    places.refusal(folder)
}

/// The places on this PC that matter to [`refusal`].
struct Places {
    home: Option<PathBuf>,
    system: Vec<PathBuf>,
    /// Lies inside a system folder on Windows, and is fine.
    temp: PathBuf,
    /// This program.
    own: Option<PathBuf>,
}

impl Places {
    fn refusal(&self, folder: &Path) -> Option<&'static str> {
        let real = |path: &Path| fs::canonicalize(path).ok();
        match fs::symlink_metadata(folder) {
            Ok(meta) if meta.is_dir() => {}
            _ => return Some("It isn't an ordinary folder."),
        }
        let Some(folder) = real(folder) else { return Some("It can't be read.") };
        let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
            return Some("A whole drive can't be locked. Pick a folder on it.");
        };
        if name.len() + STORE_ENDING.len() > 255 {
            return Some("Its name is too long.");
        }
        if folder.ancestors().any(|a| {
            a.join("header.huter").is_file()
                || a.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(STORE_ENDING))
        }) {
            return Some("It is part of an encrypted drive already.");
        }
        if self.own.as_deref().and_then(real).is_some_and(|own| own.starts_with(&folder)) {
            return Some("Hüter itself is in there.");
        }
        let temp = real(&self.temp).is_some_and(|t| folder.starts_with(&t) && folder != t);
        if !temp {
            for system in self.system.iter().filter_map(|p| real(p)) {
                if folder.starts_with(&system) || system.starts_with(&folder) {
                    return Some("Windows or your programs need that folder.");
                }
            }
        }
        if let Some(home) = self.home.as_deref().and_then(real) {
            if home.starts_with(&folder) {
                return Some("That is your whole user folder. Pick a folder inside it.");
            }
            const STANDARD: [&str; 7] =
                ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", "OneDrive"];
            let standard = |n: &str| STANDARD.iter().any(|s| n.eq_ignore_ascii_case(s));
            let parent = folder.parent();
            // Also the same folders where a sync app has moved them.
            let synced = parent.is_some_and(|p| {
                p.parent() == Some(home.as_path())
                    && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("OneDrive"))
            });
            if standard(name) && (parent == Some(home.as_path()) || synced) {
                return Some("Windows expects that folder to stay. Make a folder inside it.");
            }
        }
        None
    }
}

/// The app that would copy the unlocked files elsewhere, going by the path.
pub fn synced_by(folder: &Path) -> Option<&'static str> {
    folder.components().find_map(|part| {
        let part = part.as_os_str().to_str()?;
        ["OneDrive", "Dropbox", "Google Drive", "iCloudDrive"]
            .into_iter()
            .find(|app| part.starts_with(app))
    })
}

/// One thing to lock.
struct Item {
    local: PathBuf,
    path: VaultPath,
    folder: bool,
    size: u64,
}

/// Lists everything under `folder` without following links. Unlike
/// [`local::walk`], nothing is passed over: what can't be locked is named.
fn scan(folder: &Path) -> (Vec<Item>, Look) {
    let mut items = Vec::new();
    let mut look = Look::default();
    let mut seen = BTreeSet::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(dir) = open.pop() {
        let entries = match local::read_dir_or_empty(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                look.blockers.push((dir, err.to_string()));
                continue;
            }
        };
        for entry in entries {
            let meta = match fs::symlink_metadata(&entry) {
                Ok(meta) => meta,
                Err(err) => {
                    look.blockers.push((entry, err.to_string()));
                    continue;
                }
            };
            let kind = meta.file_type();
            let why = if kind.is_symlink() {
                Some("it is a link, not a file")
            } else if !kind.is_file() && !kind.is_dir() {
                Some("it isn't an ordinary file")
            } else if local::only_in_cloud(&meta) {
                Some("it is only online. Download it first")
            } else if entry.file_name().is_some_and(|n| n == "header.huter") {
                Some("there is an encrypted drive in there")
            } else {
                None
            };
            if let Some(why) = why {
                look.blockers.push((entry, why.into()));
                continue;
            }
            if kind.is_file() && is_leftover(&entry) {
                continue;
            }
            let path = entry.strip_prefix(folder).ok().and_then(local::to_vault);
            let Some(path) = path else {
                look.blockers.push((entry, "its name can't be stored".into()));
                continue;
            };
            if !seen.insert(path.clone()) {
                look.blockers.push((entry, "another file has what counts as the same name".into()));
                continue;
            }
            let size = if kind.is_file() { meta.len() } else { 0 };
            if kind.is_dir() {
                open.push(entry.clone());
            } else {
                look.files += 1;
                look.bytes += size;
            }
            items.push(Item { local: entry, path, folder: kind.is_dir(), size });
        }
    }
    // A folder comes before what is in it.
    items.sort_by(|a, b| a.path.cmp(&b.path));
    look.blockers.sort();
    (items, look)
}

/// Half a file that an unlock left behind when it was cut short.
fn is_leftover(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(PART_ENDING))
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Removes what [`is_leftover`] names, under `folder`.
fn sweep(folder: &Path) {
    for entry in local::read_dir_or_empty(folder).unwrap_or_default() {
        match fs::symlink_metadata(&entry) {
            Ok(meta) if meta.is_dir() => sweep(&entry),
            Ok(meta) if meta.is_file() && is_leftover(&entry) => {
                let _ = files::remove(&entry);
            }
            _ => {}
        }
    }
}

/// Says what locking `folder` would take in, and what stands in its way.
pub fn look(folder: &Path) -> Look {
    scan(folder).1
}

impl Vault {
    /// The folder this vault locks, if it is the vault of a locked folder.
    pub fn locks(&self) -> Option<PathBuf> {
        folder_for(self.folder())
    }

    /// Marks a new vault as belonging to the folder beside it, which is still
    /// there and not yet encrypted.
    pub fn begin_folder_lock(&mut self) -> Result<()> {
        set_state(self.folder(), FolderState::Partial)
    }

    /// Encrypts the folder into the vault and removes it.
    ///
    /// Every file is encrypted and checked before the first original goes, so
    /// an error or a stop on the way leaves the folder as it was. If the
    /// person removed files since unlocking, nothing happens without
    /// `allow_removals`: the call ends with [`VaultError::WouldRemove`].
    ///
    /// `progress` gets the bytes looked at so far; return `false` to stop.
    pub fn lock_folder(
        &mut self,
        allow_removals: bool,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<LockReport> {
        self.writable()?;
        let store = self.folder().to_path_buf();
        let folder = self.locks().ok_or(VaultError::NotAVault)?;
        let mut report = LockReport::default();
        let state = state(&store);
        if state == FolderState::Locked {
            return Ok(report);
        }
        if !fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
            return Err(VaultError::FolderGone(folder.display().to_string()));
        }
        if stranger(&store, &folder)? {
            return Err(VaultError::Exists(folder.display().to_string()));
        }
        sweep(&folder);
        let (items, look) = scan(&folder);
        if let Some((path, why)) = look.blockers.first() {
            let more = look.blockers.len() - 1;
            let more = if more > 0 { format!(" (and {more} more)") } else { String::new() };
            return Err(VaultError::CantLock(format!("{}: {why}{more}", path.display())));
        }

        // Only a folder that was complete says anything by what it lacks.
        if state == FolderState::Unlocked {
            let there = |path: &VaultPath, folder: bool| {
                items
                    .binary_search_by(|item| item.path.cmp(path))
                    .is_ok_and(|at| items[at].folder == folder)
            };
            let gone: Vec<VaultPath> =
                self.index.files.keys().filter(|p| !there(p, false)).cloned().collect();
            if !gone.is_empty() && !allow_removals {
                return Err(VaultError::WouldRemove(gone.len() as u64));
            }
            for path in &gone {
                if let Some(entry) = self.index.files.remove(path) {
                    self.index.removed.insert(entry.id.to_string());
                }
            }
            report.removed = gone.len() as u64;
            self.index.folders.retain(|p| there(p, true));
        }

        let mut originals: Vec<Original> = Vec::new();
        let mut unsaved = 0;
        let mut done = 0;
        for item in &items {
            if item.folder {
                self.free_for(&item.path, true)?;
                self.add_parents(&item.path);
                self.index.folders.insert(item.path.clone());
                continue;
            }
            if !progress(done) {
                self.save_index()?;
                return Err(VaultError::Stopped);
            }
            let original = match self.already_holds(&item.path, &item.local) {
                Some(original) => original,
                None => {
                    let replace = self.contains(&item.path);
                    let before = done;
                    let mut go_on = true;
                    let added = self.replace_file(&item.local, &item.path, replace, &mut |n| {
                        go_on = progress(before + n);
                    });
                    let (_, original) = added.map_err(|err| self.unless_unplugged(err))?;
                    unsaved += 1;
                    if !go_on {
                        self.save_index()?;
                        return Err(VaultError::Stopped);
                    }
                    original
                }
            };
            done += item.size;
            originals.push(original);
            if unsaved == SAVE_EVERY {
                self.save_index()?;
                unsaved = 0;
            }
        }
        self.save_index()?;
        self.delete_removed();

        // From here on, the folder is no longer complete.
        set_state(&store, FolderState::Partial)?;
        for original in originals {
            writable_again(&original.local);
            match self.delete_original(&original) {
                Ok(()) => report.locked += 1,
                Err(why) => report.left.push((original.local, why)),
            }
        }
        // Children come before their parents, and a folder that still holds
        // something stays.
        for item in items.iter().rev().filter(|item| item.folder) {
            let _ = fs::remove_dir(&item.local);
        }
        if fs::remove_dir(&folder).is_ok() {
            files::sync_parent(&folder);
            set_state(&store, FolderState::Locked)?;
        } else if report.left.is_empty() {
            report.left.push((folder, "something new is in it, or a program is using it".into()));
        }
        Ok(report)
    }

    /// Writes the folder back out, beside the vault. A file that is already
    /// there is never overwritten. Does nothing if the folder is unlocked.
    ///
    /// `progress` gets the bytes written so far; return `false` to stop.
    pub fn unlock_folder(&mut self, progress: &mut dyn FnMut(u64) -> bool) -> Result<UnlockReport> {
        self.writable()?;
        let store = self.folder().to_path_buf();
        let folder = self.locks().ok_or(VaultError::NotAVault)?;
        let mut report = UnlockReport::default();
        match state(&store) {
            FolderState::Unlocked => return Ok(report),
            FolderState::Locked | FolderState::Partial => {}
        }
        if stranger(&store, &folder)? {
            return Err(VaultError::Exists(folder.display().to_string()));
        }
        set_state(&store, FolderState::Partial)?;
        fs::create_dir_all(&folder)?;
        sweep(&folder);
        for path in &self.index.folders {
            fs::create_dir_all(folder.join(path.to_local()))?;
        }
        let mut done = 0;
        for (path, entry) in &self.index.files {
            if !progress(done) {
                return Err(VaultError::Stopped);
            }
            done += entry.size;
            let target = folder.join(path.to_local());
            if fs::symlink_metadata(&target).is_ok() {
                if !self.matches(path, &target) {
                    report.kept += 1;
                }
                continue;
            }
            match self.copy_file_out(path, &target) {
                Ok(_) => report.restored += 1,
                Err(err) if matches!(err.code(), "drive-full" | "unplugged") => return Err(err),
                Err(err) => report.failed.push((path.to_string(), err.to_string())),
            }
        }
        // With a file missing, locking must not read that as removed.
        if report.failed.is_empty() {
            set_state(&store, FolderState::Unlocked)?;
        }
        Ok(report)
    }

    /// Whether the file at `local` has the content of `path`.
    fn matches(&self, path: &VaultPath, local: &Path) -> bool {
        let ours = self.open(path).ok().and_then(|file| hash_of(file).ok());
        ours.is_some() && ours == File::open(local).ok().and_then(|file| hash_of(file).ok())
    }
}

/// Windows won't delete a file marked read-only.
fn writable_again(path: &Path) {
    #[cfg(windows)]
    if let Ok(meta) = fs::metadata(path) {
        let mut permissions = meta.permissions();
        if permissions.readonly() {
            #[allow(clippy::permissions_set_readonly_false)] // Only built for Windows.
            permissions.set_readonly(false);
            let _ = fs::set_permissions(path, permissions);
        }
    }
    #[cfg(not(windows))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use hu_crypto::{Cipher, kdf::KdfParams};
    use tempfile::TempDir;

    use super::*;
    use crate::{NewMethod, NewVault, Secret, trust::MemoryTrustStore};

    const PASSWORD: &str = "otter-lamp-gravel-sunday";

    fn yes(_: u64) -> bool {
        true
    }

    /// `Papers` with a little in it, and a new vault beside it.
    fn papers() -> (TempDir, PathBuf, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Papers");
        fs::create_dir_all(folder.join("tax/2026")).unwrap();
        fs::create_dir(folder.join("empty")).unwrap();
        fs::write(folder.join("note.txt"), b"a note").unwrap();
        fs::write(folder.join("tax/2026/return.pdf"), vec![3; 200_000]).unwrap();
        let new = NewVault {
            name: "Papers",
            cipher: Cipher::default(),
            method: NewMethod::Password { password: PASSWORD },
            kdf: KdfParams::MINIMUM,
        };
        let store = store_for(&folder).unwrap();
        let mut vault = Vault::create(&store, &new, &MemoryTrustStore::default(), 0).unwrap().vault;
        vault.begin_folder_lock().unwrap();
        (dir, folder, vault)
    }

    fn reopen(vault: Vault) -> Vault {
        let store = vault.folder().to_path_buf();
        drop(vault);
        let trust = MemoryTrustStore::default();
        Vault::unlock(&store, &Secret::Password(PASSWORD), None, &trust, 0).unwrap()
    }

    #[test]
    fn a_folder_is_locked_unlocked_and_locked_again() {
        let (_dir, folder, mut vault) = papers();
        let report = vault.lock_folder(false, &mut yes).unwrap();
        assert_eq!((report.locked, report.left.len()), (2, 0));
        assert!(!folder.exists());
        assert_eq!(state(vault.folder()), FolderState::Locked);

        let mut vault = reopen(vault);
        assert_eq!(vault.unlock_folder(&mut yes).unwrap().restored, 2);
        assert_eq!(state(vault.folder()), FolderState::Unlocked);
        assert_eq!(fs::read(folder.join("note.txt")).unwrap(), b"a note");
        assert_eq!(fs::read(folder.join("tax/2026/return.pdf")).unwrap(), vec![3; 200_000]);
        assert!(folder.join("empty").is_dir());

        // Changed, added and removed while open.
        fs::write(folder.join("note.txt"), b"another").unwrap();
        fs::write(folder.join("new.txt"), b"new").unwrap();
        fs::remove_dir_all(folder.join("tax")).unwrap();
        assert!(matches!(vault.lock_folder(false, &mut yes), Err(VaultError::WouldRemove(1))));
        assert!(folder.join("note.txt").exists());
        let report = vault.lock_folder(true, &mut yes).unwrap();
        assert_eq!((report.locked, report.removed), (2, 1));
        assert!(!folder.exists());

        let mut vault = reopen(vault);
        vault.unlock_folder(&mut yes).unwrap();
        assert_eq!(fs::read(folder.join("note.txt")).unwrap(), b"another");
        assert_eq!(fs::read(folder.join("new.txt")).unwrap(), b"new");
        assert!(!folder.join("tax").exists());
    }

    #[test]
    fn a_file_marked_read_only_is_locked_too() {
        let (_dir, folder, mut vault) = papers();
        let note = folder.join("note.txt");
        let mut permissions = fs::metadata(&note).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&note, permissions).unwrap();
        assert!(vault.lock_folder(false, &mut yes).unwrap().left.is_empty());
        assert!(!folder.exists());
    }

    #[test]
    fn a_stopped_lock_leaves_every_file_where_it_was() {
        let (_dir, folder, mut vault) = papers();
        let mut calls = 0;
        let stopped = vault.lock_folder(false, &mut |_| {
            calls += 1;
            calls < 2
        });
        assert!(matches!(stopped, Err(VaultError::Stopped)));
        assert!(folder.join("note.txt").exists());
        assert!(folder.join("tax/2026/return.pdf").exists());
        assert_eq!(vault.lock_folder(false, &mut yes).unwrap().locked, 2);
    }

    #[test]
    fn an_unlock_cut_short_never_removes_anything_from_the_vault() {
        let (_dir, folder, mut vault) = papers();
        vault.lock_folder(false, &mut yes).unwrap();
        let mut calls = 0;
        let stopped = vault.unlock_folder(&mut |_| {
            calls += 1;
            calls < 2
        });
        assert!(matches!(stopped, Err(VaultError::Stopped)));
        assert_eq!(state(vault.folder()), FolderState::Partial);
        // Half a file, as a power cut would leave it.
        let half = folder.join(format!("{}{PART_ENDING}", "0".repeat(32)));
        fs::write(&half, b"half").unwrap();

        // Locked straight away, without finishing the unlock.
        let report = vault.lock_folder(false, &mut yes).unwrap();
        assert_eq!(report.removed, 0);
        assert!(!folder.exists());
        assert_eq!(vault.unlock_folder(&mut yes).unwrap().restored, 2);
        assert!(!half.exists());
    }

    #[test]
    fn a_damaged_copy_is_never_taken_as_removed() {
        let (_dir, folder, mut vault) = papers();
        vault.lock_folder(false, &mut yes).unwrap();
        // Damage every encrypted file.
        for dir in local::read_dir_or_empty(&vault.folder().join("files")).unwrap() {
            for file in local::read_dir_or_empty(&dir).unwrap() {
                fs::write(file, b"rubbish").unwrap();
            }
        }
        let report = vault.unlock_folder(&mut yes).unwrap();
        assert_eq!((report.restored, report.failed.len()), (0, 2));
        assert_eq!(state(vault.folder()), FolderState::Partial);
        assert_eq!(vault.lock_folder(true, &mut yes).unwrap().removed, 0);
        assert!(!folder.exists());
        assert_eq!(vault.list().iter().filter(|e| !e.folder).count(), 2);
    }

    #[test]
    fn something_else_of_the_same_name_is_left_alone() {
        let (_dir, folder, mut vault) = papers();
        vault.lock_folder(false, &mut yes).unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("note.txt"), b"a stranger").unwrap();
        assert!(matches!(vault.unlock_folder(&mut yes), Err(VaultError::Exists(_))));
        assert!(matches!(vault.lock_folder(true, &mut yes), Err(VaultError::Exists(_))));
        assert_eq!(fs::read(folder.join("note.txt")).unwrap(), b"a stranger");
    }

    #[test]
    fn a_folder_that_is_gone_is_not_read_as_emptied() {
        let (dir, folder, mut vault) = papers();
        vault.lock_folder(false, &mut yes).unwrap();
        vault.unlock_folder(&mut yes).unwrap();
        fs::rename(&folder, dir.path().join("Moved")).unwrap();
        assert!(matches!(vault.lock_folder(true, &mut yes), Err(VaultError::FolderGone(_))));
        assert_eq!(vault.list().iter().filter(|e| !e.folder).count(), 2);
    }

    #[test]
    fn nothing_is_locked_while_something_cannot_be() {
        let (_dir, folder, mut vault) = papers();
        // A drive kept inside the folder, which would be encrypted a second time.
        fs::write(folder.join("header.huter"), b"").unwrap();
        assert_eq!(look(&folder).blockers.len(), 1);
        assert!(matches!(vault.lock_folder(false, &mut yes), Err(VaultError::CantLock(_))));
        assert!(folder.join("note.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_never_followed_or_locked() {
        let (dir, folder, mut vault) = papers();
        // USB stick formats have no links, so this may not be possible.
        if std::os::unix::fs::symlink(dir.path(), folder.join("shortcut")).is_err() {
            return;
        }
        assert_eq!(look(&folder).blockers.len(), 1);
        assert!(matches!(vault.lock_folder(false, &mut yes), Err(VaultError::CantLock(_))));
        assert!(folder.join("note.txt").exists());
    }

    #[test]
    fn folders_that_must_stay_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let system = dir.path().join("system");
        for folder in ["home/Documents/Papers", "home/OneDrive/Documents", "system/inner", "temp/x"]
        {
            fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        fs::create_dir_all(home.join("Vault.huterlock/files")).unwrap();
        let places = Places {
            home: Some(home.clone()),
            system: vec![system.clone(), dir.path().join("temp")],
            temp: dir.path().join("temp"),
            own: None,
        };
        for refused in [
            dir.path().to_path_buf(),
            home.clone(),
            home.join("Documents"),
            home.join("OneDrive/Documents"),
            home.join("Vault.huterlock/files"),
            system.join("inner"),
            system,
        ] {
            assert!(places.refusal(&refused).is_some(), "{refused:?}");
        }
        assert_eq!(places.refusal(&home.join("Documents/Papers")), None);
        assert_eq!(places.refusal(&dir.path().join("temp/x")), None);
    }

    #[test]
    fn a_locked_folder_is_found_by_its_vault() {
        let (dir, folder, vault) = papers();
        assert_eq!(stores_in(dir.path()), [vault.folder().to_path_buf()]);
        assert_eq!(folder_for(vault.folder()), Some(folder));
        assert_eq!(vault.locks(), folder_for(vault.folder()));
        assert_eq!(folder_for(Path::new("x/.huterlock")), None);
        assert_eq!(folder_for(Path::new("x/...huterlock")), None);
    }
}

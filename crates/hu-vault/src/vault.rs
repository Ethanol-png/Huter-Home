//! Making, opening and using a vault.

use std::{
    collections::HashMap,
    fs::{self, File, TryLockError},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use hu_crypto::{
    Cipher, Key32,
    authenticator::{ConfirmedSetup, SetupKey},
    kdf::KdfParams,
    password,
    pq::{KeyPair, PublicKey},
    recovery::RecoveryCode,
    stream::{self, OpenReader, SealWriter},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    DriveId, Method, Result, VaultError, VaultPath, files,
    folder::PART_ENDING,
    header::{Header, MAX_HEADER, NewLock, Opener, Slot},
    index::{FileEntry, FileId, Index},
    local, loose,
    trust::{TrustRecord, TrustStore},
};

/// The folder a vault gets on a USB stick.
pub const VAULT_FOLDER: &str = "Huter Drive";

const HEADER: &str = "header.huter";
const HEADER_BACKUP: &str = "header.backup";
const LOCK: &str = "in-use.lock";
const FILES: &str = "files";
const NOTE: &str = "READ ME.txt";
const PART: &str = "part";
const NOTE_TEXT: &str = "\
This folder is a Huter Drive: an encrypted vault.\r\n\
\r\n\
To open it you need Huter Home, which is free and open source:\r\n\
https://github.com/Ethanol-png/Huter-Home\r\n\
\r\n\
Don't change, rename or delete anything in here by hand. The files are\r\n\
encrypted, and nobody can bring them back without the password, key file or\r\n\
recovery code. That includes the people who make Huter.\r\n";
const MAX_META: u32 = 64 * 1024;
/// The file list is saved after this many added files, and at the end.
const SAVE_EVERY: u64 = 64;

/// What can be read from a vault without opening it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    /// The drive's random id.
    pub drive_id: DriveId,
    /// The name its owner gave it. Not secret.
    pub name: String,
    /// What it opens with.
    pub method: Method,
    /// How its files are encrypted.
    pub cipher: Cipher,
    /// When it was made, in seconds since 1970.
    pub created: u64,
}

/// Settings for a new vault.
pub struct NewVault<'a> {
    /// A name for the drive. Anyone holding the stick can read it.
    pub name: &'a str,
    /// The choice from the "Cipher" menu.
    pub cipher: Cipher,
    /// The choice from the "Encryption type" menu.
    pub method: NewMethod<'a>,
    /// How much work a password guess costs.
    pub kdf: KdfParams,
}

/// What a new lock needs, one variant for each [`Method`].
pub enum NewMethod<'a> {
    /// A password.
    Password {
        /// The new password.
        password: &'a str,
    },
    /// A password and an authenticator app.
    PasswordAuthenticator {
        /// The new password.
        password: &'a str,
        /// Proof that the app was set up and shows the right codes.
        setup: &'a ConfirmedSetup,
    },
    /// A post-quantum key file.
    PostQuantum {
        /// The public key of whoever should be able to open the drive.
        public_key: &'a PublicKey,
    },
    /// A post-quantum key file and an authenticator app.
    PostQuantumAuthenticator {
        /// The public key of whoever should be able to open the drive.
        public_key: &'a PublicKey,
        /// Proof that the app was set up and shows the right codes.
        setup: &'a ConfirmedSetup,
    },
}

impl NewMethod<'_> {
    fn method(&self) -> Method {
        match self {
            Self::Password { .. } => Method::Password,
            Self::PasswordAuthenticator { .. } => Method::PasswordAuthenticator,
            Self::PostQuantum { .. } => Method::PostQuantum,
            Self::PostQuantumAuthenticator { .. } => Method::PostQuantumAuthenticator,
        }
    }

    fn setup(&self) -> Option<&ConfirmedSetup> {
        match self {
            Self::PasswordAuthenticator { setup, .. }
            | Self::PostQuantumAuthenticator { setup, .. } => Some(setup),
            _ => None,
        }
    }

    fn slot(&self, drive: DriveId, key: &Key32, name: &str, kdf: KdfParams) -> Result<Slot> {
        let lock = match self {
            Self::Password { password } | Self::PasswordAuthenticator { password, .. } => {
                if !password::check(password, &[name]).good_enough {
                    return Err(VaultError::WeakPassword);
                }
                NewLock::Password(password, kdf)
            }
            Self::PostQuantum { public_key }
            | Self::PostQuantumAuthenticator { public_key, .. } => NewLock::PublicKey(public_key),
        };
        let second = self.setup().map(|s| s.setup_key().factor());
        Slot::new(drive, key, lock, second.as_ref())
    }
}

/// A new vault, open and ready, with the things to print on its card.
#[derive(Debug)]
pub struct Created {
    /// The open vault.
    pub vault: Vault,
    /// Opens the drive when everything else is lost. Shown once.
    pub recovery_code: RecoveryCode,
}

/// What someone opens a drive with.
pub enum Secret<'a> {
    /// The password.
    Password(&'a str),
    /// A key file and the passphrase that protects it.
    KeyFile {
        /// The content of the key file.
        file: &'a [u8],
        /// Its passphrase.
        passphrase: &'a str,
    },
    /// The recovery code from the card. Works on its own.
    RecoveryCode(&'a str),
}

/// The authenticator half.
pub enum SecondFactor<'a> {
    /// Six digits from the app. Works on PCs that already hold the setup key.
    Code(&'a str),
    /// The setup key from the recovery card, for a PC that doesn't.
    SetupKey {
        /// The key as typed.
        key: &'a str,
        /// Whether to keep it here, so that codes work next time.
        remember: bool,
    },
}

/// A file or folder in a vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its name, with folders.
    pub path: VaultPath,
    /// Whether it is a folder.
    pub folder: bool,
    /// Size in bytes; 0 for folders.
    pub size: u64,
    /// When it was last changed, in seconds since 1970.
    pub modified: Option<u64>,
}

/// What happened while adding files.
#[derive(Debug, Default, Clone, Serialize)]
pub struct AddReport {
    /// Files encrypted onto the drive.
    pub added: u64,
    /// Their total size.
    pub bytes: u64,
    /// Originals deleted after their encrypted copy was read back and matched.
    pub originals_deleted: u64,
    /// What was left alone, and why.
    pub skipped: Vec<(PathBuf, String)>,
}

/// The result of reading every file on the drive.
#[derive(Debug, Default, Clone, Serialize)]
pub struct CheckReport {
    /// Files that are intact.
    pub intact: u64,
    /// Files that were changed or damaged.
    pub damaged: Vec<VaultPath>,
    /// Files that are gone from the stick.
    pub missing: Vec<VaultPath>,
}

/// Something that was put right while opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Repair {
    Header,
    Index,
    Files,
}

/// An open vault. Dropping it locks it again and wipes its keys from memory.
pub struct Vault {
    folder: PathBuf,
    header: Header,
    drive_key: Key32,
    files_key: Key32,
    pub(crate) index: Index,
    setup_key: Option<SetupKey>,
    trusted: bool,
    repairs: Vec<Repair>,
    /// Held while the vault is open. `None` when the stick can't be written.
    lock: Option<File>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("folder", &self.folder)
            .field("drive_id", &self.header.drive_id)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize, Deserialize)]
struct Meta {
    path: VaultPath,
    modified: Option<u64>,
}

impl Vault {
    /// Makes a vault in `folder`, which must be new or empty.
    ///
    /// Nothing outside that folder is touched. If `method` uses an
    /// authenticator, this PC is remembered as trusted when its credential
    /// store allows it; see [`Vault::is_trusted_pc`].
    pub fn create(
        folder: &Path,
        new: &NewVault<'_>,
        trust: &dyn TrustStore,
        now: u64,
    ) -> Result<Created> {
        let fresh = match fs::read_dir(folder) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return Err(VaultError::NotEmpty);
                }
                false
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => true,
            Err(err) if err.kind() == io::ErrorKind::NotADirectory => {
                return Err(VaultError::NotEmpty);
            }
            Err(err) => return Err(err.into()),
        };
        let name = clean_name(new.name)?;
        let drive_id = DriveId::random()?;
        let drive_key = Key32::random()?;
        let recovery_code = RecoveryCode::generate()?;
        let slots = vec![
            new.method.slot(drive_id, &drive_key, &name, new.kdf)?,
            Slot::new(drive_id, &drive_key, NewLock::Recovery(&recovery_code), None)?,
        ];
        let header = Header {
            drive_id,
            name,
            method: new.method.method(),
            cipher: new.cipher,
            created: now,
            slots,
        };

        fs::create_dir_all(folder)?;
        let build = || -> Result<Vault> {
            let lock = take_lock(folder)?;
            if lock.is_none() {
                return Err(VaultError::ReadOnly);
            }
            fs::create_dir(folder.join(FILES))?;
            let mut vault = Vault {
                folder: folder.to_path_buf(),
                files_key: files_key(&drive_key, drive_id),
                drive_key,
                index: Index::default(),
                setup_key: new.method.setup().map(|s| s.setup_key().clone()),
                trusted: false,
                repairs: Vec::new(),
                lock,
                header,
            };
            vault.save_index()?;
            vault.save_header()?;
            fs::write(folder.join(NOTE), NOTE_TEXT)?;
            Ok(vault)
        };
        let mut vault = build().inspect_err(|_| {
            // Only tidy up a folder that this call made itself.
            if fresh {
                let _ = fs::remove_dir_all(folder);
            }
        })?;
        files::sync_parent(folder);
        if let Some(setup) = new.method.setup() {
            vault.trust(setup, trust);
        }
        Ok(Created { vault, recovery_code })
    }

    /// Reads what kind of vault is in `folder`, without opening it. Anyone
    /// could have written this, so use it only to decide what to ask for.
    pub fn inspect(folder: &Path) -> Result<Info> {
        let (_, header) = read_headers(folder)?.swap_remove(0);
        Ok(info(&header))
    }

    /// Opens the vault in `folder`.
    ///
    /// `now` is the current time in seconds since 1970.
    pub fn unlock(
        folder: &Path,
        secret: &Secret<'_>,
        second: Option<&SecondFactor<'_>>,
        trust: &dyn TrustStore,
        now: u64,
    ) -> Result<Self> {
        let headers = read_headers(folder)?;
        let lock = take_lock(folder)?;
        let method = headers[0].1.method;
        let drive_id = headers[0].1.drive_id;

        let recovery;
        let pair;
        let opener = match secret {
            Secret::RecoveryCode(text) => {
                recovery = RecoveryCode::parse(text)?;
                Opener::Recovery(&recovery)
            }
            Secret::Password(_) if method.needs_key_file() => {
                return Err(VaultError::WrongKind("a key file"));
            }
            Secret::KeyFile { .. } if !method.needs_key_file() => {
                return Err(VaultError::WrongKind("a password"));
            }
            Secret::Password(password) => Opener::Password(password),
            Secret::KeyFile { file, passphrase } => {
                pair = KeyPair::from_key_file(file, passphrase)?;
                Opener::KeyPair(&pair)
            }
        };

        let needs_second =
            method.needs_authenticator() && !matches!(secret, Secret::RecoveryCode(_));
        let second = if needs_second {
            let second = second.ok_or(VaultError::NeedsSecondFactor)?;
            Some(resolve_second(drive_id, second, trust, now)?)
        } else {
            None
        };
        let factor = second.as_ref().map(|s| s.key().factor());

        let mut opened = Err(VaultError::WrongSecret);
        for (position, (bytes, header)) in headers.iter().enumerate() {
            match header.open_slot(&opener, factor.as_ref()) {
                Ok(key) => match header.verify(bytes, &key) {
                    Ok(()) => {
                        opened = Ok((position, key));
                        break;
                    }
                    // The key is right, but the settings around it were
                    // changed. Better to say so than to blame the password.
                    Err(err) => opened = Err(err),
                },
                Err(err @ VaultError::Crypto(_)) => opened = Err(err),
                Err(_) => {}
            }
        }
        let (position, drive_key) = opened?;

        let mut repairs = Vec::new();
        let whole = headers.len() == 1 && files_match(folder, &headers[0].0);
        let header = headers
            .into_iter()
            .nth(position)
            .map(|(_, header)| header)
            .ok_or(VaultError::DamagedHeader)?;
        let index = match Index::load(folder, header.cipher, &drive_key, drive_id) {
            Err(VaultError::DamagedIndex) => {
                repairs.push(Repair::Index);
                Index::default()
            }
            other => other?,
        };

        let trusted = second.as_ref().is_some_and(|s| s.accept(drive_id, trust));
        let mut vault = Self {
            folder: folder.to_path_buf(),
            files_key: files_key(&drive_key, drive_id),
            drive_key,
            index,
            setup_key: second.map(Second::into_key),
            trusted,
            repairs,
            lock,
            header,
        };
        if vault.lock.is_some() {
            if !whole {
                vault.save_header()?;
                vault.repairs.push(Repair::Header);
            }
            // Some programs leave out empty folders when they copy a vault.
            create_dir(&folder.join(FILES))?;
            vault.tidy()?;
        }
        Ok(vault)
    }

    /// Name, encryption type and so on.
    pub fn info(&self) -> Info {
        info(&self.header)
    }

    /// Where the vault is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether files can only be read, for example on a write-protected stick.
    pub fn is_read_only(&self) -> bool {
        self.lock.is_none()
    }

    /// Whether this PC keeps the drive's setup key, so that codes work here.
    pub fn is_trusted_pc(&self) -> bool {
        self.trusted
    }

    /// What was put right while opening: `header`, `index` or `files`.
    pub fn repairs(&self) -> Vec<&'static str> {
        self.repairs
            .iter()
            .map(|r| match r {
                Repair::Header => "header",
                Repair::Index => "index",
                Repair::Files => "files",
            })
            .collect()
    }

    /// Everything in the vault, sorted by name.
    pub fn list(&self) -> Vec<Entry> {
        let folders = self.index.folders.iter().map(|path| Entry {
            path: path.clone(),
            folder: true,
            size: 0,
            modified: None,
        });
        let files = self.index.files.iter().map(|(path, file)| Entry {
            path: path.clone(),
            folder: false,
            size: file.size,
            modified: file.modified,
        });
        let mut all: Vec<Entry> = folders.chain(files).collect();
        all.sort_by(|a, b| a.path.cmp(&b.path));
        all
    }

    /// Whether there is a file with this name.
    pub fn contains(&self, path: &VaultPath) -> bool {
        self.index.files.contains_key(path)
    }

    /// Encrypts everything `source` yields into the vault as `path`.
    pub fn add(
        &mut self,
        path: &VaultPath,
        source: impl Read,
        modified: Option<u64>,
        replace: bool,
    ) -> Result<u64> {
        self.writable()?;
        let (size, _) = self.add_unsaved(path, source, modified, replace, &mut |_| {})?;
        self.save_index()?;
        self.delete_removed();
        Ok(size)
    }

    /// Encrypts a file or a whole folder into the vault, inside `into` if given.
    /// It keeps its name.
    ///
    /// With `delete_originals`, each original is deleted, but only once its
    /// encrypted copy was read back from the drive and matched. `progress`
    /// gets the total bytes so far; return `false` from it to stop early.
    pub fn add_from_pc(
        &mut self,
        source: &Path,
        into: Option<&VaultPath>,
        delete_originals: bool,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<AddReport> {
        self.writable()?;
        let found = local::walk(source, &[fs::canonicalize(&self.folder)?])?;
        // A folder keeps its own name in the vault. A whole disk has none.
        let base = source.file_name().and(source.parent()).unwrap_or(source);
        let how = How { base, into, delete_originals, keep_both: false };
        self.add_found(found, &how, progress).map_err(|err| self.unless_unplugged(err))
    }

    /// Moves what lies beside the vault on its stick into it: everything that
    /// [`loose::beside`] names. Each original is deleted only once its
    /// encrypted copy was read back from the stick and matched, so pulling
    /// the stick out half way loses nothing. A name that is taken gets a
    /// number.
    pub fn move_in(&mut self, progress: &mut dyn FnMut(u64) -> bool) -> Result<AddReport> {
        self.writable()?;
        let stick = self.folder.parent().ok_or(VaultError::NotAVault)?.to_path_buf();
        let except = [fs::canonicalize(&self.folder)?];
        let mut found = local::Found::default();
        for top in loose::beside(&stick)? {
            let more = local::walk(&top, &except)?;
            found.all.extend(more.all);
            found.skipped.extend(more.skipped);
        }
        let folders: Vec<PathBuf> =
            found.all.iter().filter(|(_, folder)| *folder).map(|(path, _)| path.clone()).collect();
        let how = How { base: &stick, into: None, delete_originals: true, keep_both: true };
        let report =
            self.add_found(found, &how, progress).map_err(|err| self.unless_unplugged(err))?;
        // Their names would still be there to read. Children come before their
        // parents, and a folder that still holds something stays.
        for folder in folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
        Ok(report)
    }

    fn add_found(
        &mut self,
        found: local::Found,
        how: &How<'_>,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<AddReport> {
        let mut report = AddReport { skipped: found.skipped, ..AddReport::default() };
        let mut waiting = Vec::new();
        for (local, is_folder) in found.all {
            let path = local
                .strip_prefix(how.base)
                .ok()
                .and_then(local::to_vault)
                .and_then(|p| how.into.map_or(Ok(p.clone()), |folder| p.inside(folder)).ok());
            let Some(mut path) = path else {
                if local != how.base {
                    report.skipped.push((local, "its name can't be stored".into()));
                }
                continue;
            };
            if is_folder {
                if self.free_for(&path, true).is_ok() {
                    self.add_parents(&path);
                    self.index.folders.insert(path);
                }
                continue;
            }
            if how.keep_both {
                // A move that was interrupted may have left the copy behind.
                if let Some(original) = self.already_holds(&path, &local) {
                    waiting.push(original);
                    continue;
                }
                path = self.numbered_if_taken(path);
            }
            let so_far = report.bytes;
            let mut go_on = true;
            let mut added = self.add_file(&local, &path, &mut |n| go_on = progress(so_far + n));
            // Deleting what is safely encrypted makes room on a full stick.
            if added.as_ref().is_err_and(|err| err.code() == "drive-full") && !waiting.is_empty() {
                self.delete_checked(&mut waiting, &mut report)?;
                added = self.add_file(&local, &path, &mut |n| go_on = progress(so_far + n));
            }
            match added {
                Ok((size, original)) => {
                    report.added += 1;
                    report.bytes += size;
                    if how.delete_originals {
                        waiting.push(original);
                    }
                }
                // Something is wrong with the drive, not with this one file.
                Err(err) if err.code() == "drive-full" => {
                    self.save_index()?;
                    return Err(err);
                }
                Err(err) if !self.is_there() => return Err(err),
                Err(err) => report.skipped.push((local, err.to_string())),
            }
            if report.added.is_multiple_of(SAVE_EVERY) {
                self.delete_checked(&mut waiting, &mut report)?;
            }
            if !go_on {
                break;
            }
        }
        self.delete_checked(&mut waiting, &mut report)?;
        Ok(report)
    }

    /// Encrypts a file of this PC in place of what the vault has under `path`,
    /// if `replace`. Like [`Vault::add_file`], it leaves saving to the caller.
    pub(crate) fn replace_file(
        &mut self,
        local: &Path,
        path: &VaultPath,
        replace: bool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(u64, Original)> {
        let before = fs::metadata(local)?;
        let file = BufReader::new(File::open(local)?);
        let modified = before.modified().ok().and_then(seconds);
        let (size, hash) = self.add_unsaved(path, file, modified, replace, progress)?;
        Ok((size, Original { local: local.to_path_buf(), path: path.clone(), before, hash }))
    }

    /// Encrypts one file of this PC or stick. Returns its size and what is
    /// needed to delete it safely.
    fn add_file(
        &mut self,
        local: &Path,
        path: &VaultPath,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(u64, Original)> {
        self.replace_file(local, path, false, progress)
    }

    /// Saves the file list, and only then deletes the originals whose
    /// encrypted copy reads back right.
    fn delete_checked(
        &mut self,
        waiting: &mut Vec<Original>,
        report: &mut AddReport,
    ) -> Result<()> {
        self.save_index()?;
        for original in waiting.drain(..) {
            match self.delete_original(&original) {
                Ok(()) => report.originals_deleted += 1,
                Err(why) => report.skipped.push((original.local, why)),
            }
        }
        Ok(())
    }

    /// The original, if the vault already has exactly this file under `path`.
    pub(crate) fn already_holds(&self, path: &VaultPath, local: &Path) -> Option<Original> {
        let before = fs::metadata(local).ok()?;
        if self.index.files.get(path)?.size != before.len() {
            return None;
        }
        let hash = hash_of(File::open(local).ok()?).ok()?;
        (hash_of(self.open(path).ok()?).ok()? == hash).then(|| Original {
            local: local.to_path_buf(),
            path: path.clone(),
            before,
            hash,
        })
    }

    /// `path`, or if something is there, the same name with a number.
    fn numbered_if_taken(&self, path: VaultPath) -> VaultPath {
        if self.free_for(&path, false).is_ok() {
            return path;
        }
        let text = path.as_str();
        let name = text.rfind('/').map_or(0, |at| at + 1);
        let dot = text[name..].rfind('.').filter(|at| *at > 0).map_or(text.len(), |at| name + at);
        let (stem, end) = text.split_at(dot);
        (2..1000u32)
            .filter_map(|n| VaultPath::new(&format!("{stem} ({n}){end}")).ok())
            .find(|numbered| self.free_for(numbered, false).is_ok())
            .unwrap_or(path)
    }

    /// Whether the vault is still where it was.
    fn is_there(&self) -> bool {
        self.folder.join(HEADER).exists()
    }

    /// Says that the drive is gone, when that is why something failed.
    pub(crate) fn unless_unplugged(&self, err: VaultError) -> VaultError {
        if self.is_there() { err } else { VaultError::Unplugged }
    }

    /// Opens a file for reading. A read error can come at any point, even at
    /// the end, so treat what was read as a draft until the end is reached.
    pub fn open(&self, path: &VaultPath) -> Result<FileReader> {
        let entry =
            self.index.files.get(path).ok_or_else(|| VaultError::NotFound(path.to_string()))?;
        let (reader, _) = self.open_object(entry.id).map_err(|err| damaged(path, err))?;
        Ok(FileReader { inner: reader, size: entry.size })
    }

    /// Decrypts a file, or a folder with everything in it, into `into` on
    /// this PC. Never overwrites: a second `cat.jpg` becomes `cat (2).jpg`.
    /// Returns where the files went.
    pub fn copy_out(&self, path: &VaultPath, into: &Path) -> Result<Vec<PathBuf>> {
        let parent = path.as_str().rsplit_once('/').map(|(parent, _)| parent);
        let wanted: Vec<&VaultPath> =
            self.index.files.keys().filter(|p| p.is_within(path)).collect();
        let is_folder = self.index.folders.iter().any(|f| f.is_within(path));
        if wanted.is_empty() && !is_folder {
            return Err(VaultError::NotFound(path.to_string()));
        }
        let relative = |p: &VaultPath| -> Result<PathBuf> {
            let text = match parent {
                Some(parent) => &p.as_str()[parent.len() + 1..],
                None => p.as_str(),
            };
            Ok(VaultPath::new(text)?.to_local())
        };
        for folder in self.index.folders.iter().filter(|f| f.is_within(path)) {
            fs::create_dir_all(into.join(relative(folder)?))?;
        }
        let mut written = Vec::with_capacity(wanted.len());
        for file in wanted {
            written.push(self.copy_file_out(file, &into.join(relative(file)?))?);
        }
        Ok(written)
    }

    /// Removes a file, or a folder with everything in it.
    pub fn remove(&mut self, path: &VaultPath) -> Result<()> {
        self.writable()?;
        let files: Vec<VaultPath> = self.files_within(path);
        let folders = self.folders_within(path);
        if files.is_empty() && folders.is_empty() {
            return Err(VaultError::NotFound(path.to_string()));
        }
        for file in &files {
            if let Some(entry) = self.index.files.remove(file) {
                self.index.removed.insert(entry.id.to_string());
            }
        }
        for folder in &folders {
            self.index.folders.remove(folder);
        }
        self.save_index()?;
        self.delete_removed();
        Ok(())
    }

    /// Renames or moves a file, or a folder with everything in it.
    pub fn rename(&mut self, from: &VaultPath, to: &VaultPath) -> Result<()> {
        self.writable()?;
        if to.is_within(from) {
            return Err(VaultError::BadName);
        }
        self.free_for(to, false)?;
        let files = self.files_within(from);
        let folders = self.folders_within(from);
        if files.is_empty() && folders.is_empty() {
            return Err(VaultError::NotFound(from.to_string()));
        }
        let moved =
            |p: &VaultPath| VaultPath::new(&format!("{to}{}", &p.as_str()[from.as_str().len()..]));
        // Work out every new name first, so that a bad one changes nothing.
        let files: Vec<_> =
            files.into_iter().map(|p| Ok((moved(&p)?, p))).collect::<Result<_>>()?;
        let folders: Vec<_> =
            folders.into_iter().map(|p| Ok((moved(&p)?, p))).collect::<Result<_>>()?;
        for (new, old) in files {
            if let Some(entry) = self.index.files.remove(&old) {
                self.index.files.insert(new, entry);
            }
        }
        for (new, old) in folders {
            self.index.folders.remove(&old);
            self.index.folders.insert(new);
        }
        self.add_parents(to);
        self.save_index()
    }

    /// Makes an empty folder.
    pub fn create_folder(&mut self, path: &VaultPath) -> Result<()> {
        self.writable()?;
        self.free_for(path, false)?;
        self.index.folders.insert(path.clone());
        self.add_parents(path);
        self.save_index()
    }

    /// Reads every file from start to end and reports damage.
    pub fn check(&self) -> CheckReport {
        let mut report = CheckReport::default();
        for (path, entry) in &self.index.files {
            if !self.object_path(entry.id).exists() {
                report.missing.push(path.clone());
                continue;
            }
            let read =
                self.open(path).and_then(|mut file| Ok(io::copy(&mut file, &mut io::sink())?));
            match read {
                Ok(size) if size == entry.size => report.intact += 1,
                _ => report.damaged.push(path.clone()),
            }
        }
        report
    }

    /// Changes the password, the key or the whole encryption type. The files
    /// themselves are not encrypted again.
    ///
    /// Someone who copied the stick earlier can still open that copy with the
    /// old password. If that matters, make a new drive and move the files.
    pub fn change_lock(
        &mut self,
        method: &NewMethod<'_>,
        kdf: KdfParams,
        trust: &dyn TrustStore,
    ) -> Result<()> {
        self.writable()?;
        let slot = method.slot(self.header.drive_id, &self.drive_key, &self.header.name, kdf)?;
        self.header.slots.retain(Slot::is_recovery);
        self.header.slots.insert(0, slot);
        self.header.method = method.method();
        self.save_header()?;
        self.setup_key = method.setup().map(|s| s.setup_key().clone());
        self.trusted = false;
        match method.setup() {
            Some(setup) => self.trust(setup, trust),
            None => {
                // The old setup key is of no use any more.
                let _ = trust.forget(self.header.drive_id);
            }
        }
        Ok(())
    }

    /// Changes only the password and keeps the authenticator as it is. When
    /// the drive was opened with the recovery code, the setup key isn't known,
    /// and [`Vault::change_lock`] has to be used instead.
    pub fn change_password(&mut self, password: &str, kdf: KdfParams) -> Result<()> {
        self.writable()?;
        let method = self.header.method;
        if method.needs_key_file() {
            return Err(VaultError::WrongKind("a key file"));
        }
        if !password::check(password, &[&self.header.name]).good_enough {
            return Err(VaultError::WeakPassword);
        }
        let factor = match (&self.setup_key, method.needs_authenticator()) {
            (_, false) => None,
            (Some(key), true) => Some(key.factor()),
            (None, true) => return Err(VaultError::NeedsSecondFactor),
        };
        let slot = Slot::new(
            self.header.drive_id,
            &self.drive_key,
            NewLock::Password(password, kdf),
            factor.as_ref(),
        )?;
        self.header.slots.retain(Slot::is_recovery);
        self.header.slots.insert(0, slot);
        self.save_header()
    }

    /// Makes a new recovery code. The old one stops working.
    pub fn new_recovery_code(&mut self) -> Result<RecoveryCode> {
        self.writable()?;
        let code = RecoveryCode::generate()?;
        let slot =
            Slot::new(self.header.drive_id, &self.drive_key, NewLock::Recovery(&code), None)?;
        self.header.slots.retain(|slot| !slot.is_recovery());
        self.header.slots.push(slot);
        self.save_header()?;
        Ok(code)
    }

    fn trust(&mut self, setup: &ConfirmedSetup, trust: &dyn TrustStore) {
        let record = TrustRecord::new(setup.setup_key().clone(), Some(setup.step()));
        self.trusted = trust.save(self.header.drive_id, &record).is_ok();
    }

    pub(crate) fn writable(&self) -> Result<()> {
        if self.lock.is_some() { Ok(()) } else { Err(VaultError::ReadOnly) }
    }

    fn save_header(&self) -> Result<()> {
        let bytes = self.header.to_bytes(&self.drive_key);
        files::replace(&self.folder.join(HEADER), &bytes)?;
        files::replace(&self.folder.join(HEADER_BACKUP), &bytes)?;
        Ok(())
    }

    pub(crate) fn save_index(&mut self) -> Result<()> {
        let (cipher, id) = (self.header.cipher, self.header.drive_id);
        self.index.save(&self.folder, cipher, &self.drive_key, id)
    }

    fn files_within(&self, path: &VaultPath) -> Vec<VaultPath> {
        self.index.files.keys().filter(|p| p.is_within(path)).cloned().collect()
    }

    fn folders_within(&self, path: &VaultPath) -> Vec<VaultPath> {
        self.index.folders.iter().filter(|p| p.is_within(path)).cloned().collect()
    }

    /// Checks that `path` can be created: nothing is there, and none of the
    /// folders above it is really a file.
    pub(crate) fn free_for(&self, path: &VaultPath, folder_may_exist: bool) -> Result<()> {
        let taken = self.index.files.contains_key(path)
            || (!folder_may_exist && self.index.folders.contains(path));
        if taken {
            return Err(VaultError::Exists(path.to_string()));
        }
        match parents(path).into_iter().find(|p| self.index.files.contains_key(p)) {
            Some(file) => Err(VaultError::Exists(file.to_string())),
            None => Ok(()),
        }
    }

    pub(crate) fn add_parents(&mut self, path: &VaultPath) {
        self.index.folders.extend(parents(path));
    }

    fn object_path(&self, id: FileId) -> PathBuf {
        let name = id.to_string();
        self.folder.join(FILES).join(&name[..2]).join(name)
    }

    /// Writes the encrypted file and notes it in memory. The caller saves the
    /// index; if the stick is pulled out before that, [`Vault::tidy`] finds
    /// the file again next time.
    fn add_unsaved(
        &mut self,
        path: &VaultPath,
        mut source: impl Read,
        modified: Option<u64>,
        replace: bool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(u64, [u8; 32])> {
        let old = self.index.files.get(path).map(|entry| entry.id);
        if !(replace && old.is_some()) {
            self.free_for(path, false)?;
        }
        let id = FileId::random()?;
        let target = self.object_path(id);
        if let Some(dir) = target.parent() {
            // Only this one. If the folders above are gone, the drive is too.
            if create_dir(dir)? {
                files::sync_parent(dir);
            }
        }
        let part = target.with_extension(PART);
        let mut write = || -> Result<(u64, [u8; 32])> {
            let out = BufWriter::new(File::create_new(&part)?);
            let context = file_context(id);
            let mut out = SealWriter::new(out, self.header.cipher, &self.files_key, &context)?;
            let meta = Meta { path: path.clone(), modified };
            let meta = serde_json::to_vec(&meta).map_err(io::Error::from)?;
            out.write_all(&(meta.len() as u32).to_be_bytes())?;
            out.write_all(&meta)?;
            let mut hash = Sha256::new();
            let mut size = 0;
            let mut buf = zeroize::Zeroizing::new(vec![0; stream::CHUNK]);
            loop {
                let n = match source.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                    Err(err) => return Err(err.into()),
                };
                out.write_all(&buf[..n])?;
                hash.update(&buf[..n]);
                size += n as u64;
                progress(size);
            }
            let file = out.finish()?.into_inner().map_err(io::IntoInnerError::into_error)?;
            file.sync_all()?;
            Ok((size, hash.finalize().into()))
        };
        let (size, hash) = write().inspect_err(|_| {
            let _ = files::remove(&part);
        })?;
        files::rename(&part, &target)?;

        if let Some(old) = old {
            self.index.removed.insert(old.to_string());
        }
        self.index.files.insert(path.clone(), FileEntry { id, size, modified });
        self.add_parents(path);
        Ok((size, hash))
    }

    /// Opens an encrypted file and reads its description.
    fn open_object(&self, id: FileId) -> Result<(ObjectReader, Meta)> {
        let file = BufReader::new(File::open(self.object_path(id))?);
        let mut reader =
            OpenReader::new(file, self.header.cipher, &self.files_key, &file_context(id))?;
        let mut len = [0; 4];
        reader.read_exact(&mut len)?;
        let len = u32::from_be_bytes(len);
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        if len > MAX_META {
            return Err(bad().into());
        }
        let mut meta = vec![0; len as usize];
        reader.read_exact(&mut meta)?;
        let meta = serde_json::from_slice(&meta).map_err(|_| bad())?;
        Ok((reader, meta))
    }

    pub(crate) fn copy_file_out(&self, path: &VaultPath, wanted: &Path) -> Result<PathBuf> {
        let mut source = self.open(path)?;
        let folder = wanted.parent().ok_or(VaultError::BadName)?;
        fs::create_dir_all(folder)?;
        // Its own short name: the wanted one may be as long as a name can be.
        let part = folder.join(format!("{}{PART_ENDING}", FileId::random()?));
        let mut copy = || -> Result<()> {
            let mut out = File::create_new(&part)?;
            let size = io::copy(&mut source, &mut out).map_err(|err| damaged(path, err.into()))?;
            if size != source.size {
                return Err(VaultError::DamagedFile(path.to_string()));
            }
            if let Some(modified) = self.index.files.get(path).and_then(|e| e.modified) {
                let _ = out.set_modified(UNIX_EPOCH + Duration::from_secs(modified));
            }
            out.sync_all()?;
            Ok(())
        };
        copy().inspect_err(|_| {
            let _ = files::remove(&part);
        })?;
        let target = local::unused(wanted)?;
        fs::rename(&part, &target)?;
        Ok(target)
    }

    pub(crate) fn delete_original(&self, original: &Original) -> std::result::Result<(), String> {
        let Original { local, path, before, hash } = original;
        let copy = self.open(path).map_err(|err| err.to_string())?;
        let read_back =
            hash_of(copy).map_err(|err| format!("the encrypted copy can't be read: {err}"))?;
        if read_back != *hash {
            return Err("the encrypted copy doesn't match, so the original was kept".into());
        }
        let now = fs::metadata(local).map_err(|err| err.to_string())?;
        if now.len() != before.len() || now.modified().ok() != before.modified().ok() {
            return Err("it changed in the meantime, so the original was kept".into());
        }
        fs::remove_file(local).map_err(|err| err.to_string())?;
        // Gone for good before its room on the stick is used again.
        files::sync_parent(local);
        Ok(())
    }

    /// Finishes what an unplugged stick interrupted: deletes files that were
    /// removed, and lists files that were written but not listed yet.
    fn tidy(&mut self) -> Result<()> {
        self.delete_removed();
        let known: HashMap<String, ()> =
            self.index.files.values().map(|entry| (entry.id.to_string(), ())).collect();
        let mut found = 0;
        for dir in local::read_dir_or_empty(&self.folder.join(FILES))? {
            for file in local::read_dir_or_empty(&dir)? {
                if file.extension().is_some_and(|e| e == PART) {
                    let _ = files::remove(&file);
                    continue;
                }
                let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if known.contains_key(name) || self.index.removed.contains(name) {
                    continue;
                }
                let Ok(id) = FileId::try_from(name.to_owned()) else { continue };
                // Damaged strays stay where they are; `check` can't name them.
                let Ok((mut reader, meta)) = self.open_object(id) else { continue };
                let Ok(size) = io::copy(&mut reader, &mut io::sink()) else { continue };
                let path = self.unused_name(&meta.path)?;
                let modified = meta.modified;
                self.index.files.insert(path.clone(), FileEntry { id, size, modified });
                self.add_parents(&path);
                found += 1;
            }
        }
        if found > 0 {
            self.repairs.push(Repair::Files);
        }
        if found > 0 || self.repairs.contains(&Repair::Index) {
            self.save_index()?;
        }
        Ok(())
    }

    fn unused_name(&self, path: &VaultPath) -> Result<VaultPath> {
        if self.free_for(path, false).is_ok() {
            return Ok(path.clone());
        }
        (2u32..)
            .map(|n| VaultPath::new(&format!("Recovered/{n}/{}", path.file_name())))
            .find(|p| p.as_ref().is_ok_and(|p| self.free_for(p, false).is_ok()) || p.is_err())
            .unwrap_or(Err(VaultError::BadName))
    }

    pub(crate) fn delete_removed(&mut self) {
        let ids: Vec<String> = self.index.removed.iter().cloned().collect();
        for name in ids {
            let gone = FileId::try_from(name.clone())
                .map(|id| files::remove(&self.object_path(id)).is_ok())
                .unwrap_or(true);
            if gone {
                self.index.removed.remove(&name);
            }
        }
    }
}

type ObjectReader = OpenReader<BufReader<File>>;

/// Reads one decrypted file.
pub struct FileReader {
    inner: ObjectReader,
    size: u64,
}

impl FileReader {
    /// The file's size in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }
}

impl Read for FileReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

/// Where added files go.
struct How<'a> {
    /// The part of each file's path that isn't kept.
    base: &'a Path,
    into: Option<&'a VaultPath>,
    delete_originals: bool,
    /// Give a taken name a number, where otherwise the file is left out.
    keep_both: bool,
}

/// A file that was encrypted and may now be deleted, once that is checked.
pub(crate) struct Original {
    pub(crate) local: PathBuf,
    path: VaultPath,
    before: fs::Metadata,
    hash: [u8; 32],
}

/// The authenticator half, checked but not yet accepted.
enum Second {
    Code { record: TrustRecord, step: u64 },
    Typed { key: SetupKey, remember: bool },
}

impl Second {
    fn key(&self) -> &SetupKey {
        match self {
            Self::Code { record, .. } => &record.setup_key,
            Self::Typed { key, .. } => key,
        }
    }

    fn into_key(self) -> SetupKey {
        match self {
            Self::Code { record, .. } => record.setup_key,
            Self::Typed { key, .. } => key,
        }
    }

    /// Called once the drive really opened. Returns whether this PC keeps the
    /// setup key.
    fn accept(&self, drive: DriveId, trust: &dyn TrustStore) -> bool {
        match self {
            Self::Code { record, step } => {
                let used = TrustRecord::new(record.setup_key.clone(), Some(*step));
                let _ = trust.save(drive, &used);
                true
            }
            Self::Typed { key, remember } => {
                *remember && trust.save(drive, &TrustRecord::new(key.clone(), None)).is_ok()
            }
        }
    }
}

fn resolve_second(
    drive: DriveId,
    second: &SecondFactor<'_>,
    trust: &dyn TrustStore,
    now: u64,
) -> Result<Second> {
    match second {
        SecondFactor::SetupKey { key, remember } => {
            Ok(Second::Typed { key: SetupKey::parse(key)?, remember: *remember })
        }
        SecondFactor::Code(code) => {
            let mut record = trust.load(drive)?.ok_or(VaultError::NewPc)?;
            let checked = record.check(code, now);
            if checked.is_err() {
                // Keeps count of wrong codes across restarts.
                let _ = trust.save(drive, &record);
            }
            Ok(Second::Code { step: checked?, record })
        }
    }
}

fn info(header: &Header) -> Info {
    Info {
        drive_id: header.drive_id,
        name: header.name.clone(),
        method: header.method,
        cipher: header.cipher,
        created: header.created,
    }
}

fn files_key(drive_key: &Key32, drive: DriveId) -> Key32 {
    drive_key.derive(&drive.0, &[b"huter-drive/v1/files"])
}

fn file_context(id: FileId) -> Vec<u8> {
    format!("huter-drive/v1/file/{id}").into_bytes()
}

/// Makes a folder unless it's there already. Says whether it made it.
fn create_dir(dir: &Path) -> io::Result<bool> {
    match fs::create_dir(dir) {
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        other => other.map(|()| true),
    }
}

pub(crate) fn hash_of(mut source: impl Read) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut buf = zeroize::Zeroizing::new(vec![0; stream::CHUNK]);
    loop {
        match source.read(&mut buf) {
            Ok(0) => return Ok(hash.finalize().into()),
            Ok(n) => hash.update(&buf[..n]),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
}

/// Both copies of the header that can be read, the main one first. Identical
/// copies are returned once.
fn read_headers(folder: &Path) -> Result<Vec<(Vec<u8>, Header)>> {
    let mut good: Vec<(Vec<u8>, Header)> = Vec::new();
    let mut problem = None;
    for name in [HEADER, HEADER_BACKUP] {
        match files::read_limited(&folder.join(name), MAX_HEADER) {
            Ok(bytes) => match Header::parse(&bytes) {
                Ok(header) if good.iter().all(|(other, _)| *other != bytes) => {
                    good.push((bytes, header));
                }
                Ok(_) => {}
                Err(err) => problem = Some(err),
            },
            Err(err)
                if matches!(err.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
            }
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                problem = Some(VaultError::DamagedHeader);
            }
            Err(err) => return Err(err.into()),
        }
    }
    if good.is_empty() {
        return Err(problem.unwrap_or(VaultError::NotAVault));
    }
    Ok(good)
}

fn files_match(folder: &Path, bytes: &[u8]) -> bool {
    [HEADER, HEADER_BACKUP]
        .iter()
        .all(|name| files::read_limited(&folder.join(name), MAX_HEADER).is_ok_and(|b| b == bytes))
}

/// Makes sure only one program uses the vault. Returns `None` when the stick
/// can't be written to.
fn take_lock(folder: &Path) -> Result<Option<File>> {
    let options = File::options().create(true).truncate(false).write(true).open(folder.join(LOCK));
    let file = match options {
        Ok(file) => file,
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
            ) =>
        {
            return Ok(None);
        }
        Err(err) => return Err(err.into()),
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Err(VaultError::InUse),
        // Some file systems have no locks; one user with one stick is fine.
        Err(TryLockError::Error(err)) if err.kind() == io::ErrorKind::Unsupported => Ok(Some(file)),
        Err(TryLockError::Error(err)) => Err(err.into()),
    }
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(VaultError::BadName);
    }
    Ok(name.to_owned())
}

fn damaged(path: &VaultPath, err: VaultError) -> VaultError {
    match err {
        VaultError::Io(err)
            if matches!(
                err.kind(),
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof | io::ErrorKind::NotFound
            ) =>
        {
            VaultError::DamagedFile(path.to_string())
        }
        other => other,
    }
}

/// `a`, `a/b` for `a/b/c`.
fn parents(path: &VaultPath) -> Vec<VaultPath> {
    path.as_str()
        .match_indices('/')
        .filter_map(|(at, _)| VaultPath::new(&path.as_str()[..at]).ok())
        .collect()
}

fn seconds(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

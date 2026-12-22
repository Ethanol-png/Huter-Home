//! Making backups and restoring from them.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use hu_vault::{
    Entry, NewVault, Vault, VaultError, VaultPath, crypto::recovery::RecoveryCode, local,
    trust::TrustStore,
};
use serde::{Deserialize, Serialize};

use crate::{
    Result,
    pack::{Job, PIECE, Packer, Stored},
    version::{Modified, Record, Source, Version, copy_hashed, hash_of_nothing},
};

/// The folder a backup gets on a USB drive.
pub const BACKUP_FOLDER: &str = "Huter Backup";
/// The folder that restored files are put in.
pub const RESTORE_FOLDER: &str = "Restored files";

const MARK: &str = "backup.json";
const VERSIONS: &str = "versions";
const PIECES: &str = "pieces";
const UNFINISHED: &str = "unfinished";
const DAMAGED: &str = "damaged.json";
/// An interrupted backup loses at most this much work.
const SAVE_EVERY: u64 = 1024 * 1024 * 1024;
/// More skipped files than this are only counted.
const LISTED_SKIPPED: usize = 1000;

/// What a version is, without its list of files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// When it was made, in seconds since 1970. Also its name.
    pub made: u64,
    /// The PC it came from.
    pub pc: String,
    /// The folders that were backed up, as they are called on that PC.
    pub sources: Vec<String>,
    /// Number of files.
    pub files: u64,
    /// Their total size.
    pub bytes: u64,
    /// How much of that was new and had to be stored.
    pub new_bytes: u64,
    /// How many files or folders were left out, or kept as they were in the
    /// version before.
    pub skipped: u64,
    /// The first 1,000 of them, and why.
    pub skipped_list: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Mark {
    format: u32,
}

/// An open backup.
#[derive(Debug)]
pub struct Backup {
    vault: Vault,
    versions: Vec<VersionInfo>,
    piece_size: u64,
}

/// A new backup, open and ready, with the code for its recovery card.
#[derive(Debug)]
pub struct Created {
    /// The open backup.
    pub backup: Backup,
    /// Opens the backup when everything else is lost. Shown once.
    pub recovery_code: RecoveryCode,
}

/// How far a backup, restore or check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// Bytes read so far.
    pub done: u64,
    /// Bytes there are to read, as far as is known yet.
    pub total: u64,
}

/// What a backup run did.
#[derive(Debug, Clone, Serialize)]
pub struct RunReport {
    /// The new version. `None` if the run was stopped.
    pub version: Option<VersionInfo>,
    /// The file that was read back afterwards.
    pub tried: Option<Tried>,
}

/// A file that was read back from the backup and compared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tried {
    /// Its name.
    pub path: VaultPath,
    /// Whether it is what was backed up.
    pub intact: bool,
}

/// What a restore did.
#[derive(Debug, Default, Clone, Serialize)]
pub struct RestoreReport {
    /// The new folder everything went into.
    pub folder: PathBuf,
    /// Files restored. Each was compared with what was backed up.
    pub restored: u64,
    /// Their total size.
    pub bytes: u64,
    /// Files that couldn't be restored, and why.
    pub failed: Vec<(VaultPath, String)>,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

/// The result of reading a whole version.
#[derive(Debug, Default, Clone, Serialize)]
pub struct CheckReport {
    /// Files that are intact.
    pub intact: u64,
    /// Files that can't be restored from this version any more. The next
    /// backup stores them again if they are still on the PC.
    pub damaged: Vec<VaultPath>,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

impl Backup {
    /// Makes an empty backup in `folder`, which must be new or empty.
    pub fn create(
        folder: &Path,
        new: &NewVault<'_>,
        trust: &dyn TrustStore,
        now: u64,
    ) -> Result<Created> {
        let made = Vault::create(folder, new, trust, now)?;
        let mut vault = made.vault;
        let mark = serde_json::to_vec(&Mark { format: 1 }).map_err(io::Error::from)?;
        vault.add(&name(MARK)?, &mark[..], Some(now), false)?;
        Ok(Created { backup: Self::open(vault)?, recovery_code: made.recovery_code })
    }

    /// Turns an open vault into a backup, if it is one.
    pub fn open(vault: Vault) -> Result<Self> {
        let mark: Mark = match vault.open(&name(MARK)?) {
            Ok(file) => serde_json::from_reader(file).map_err(io::Error::from)?,
            Err(VaultError::NotFound(_)) => return Err(VaultError::NotAVault),
            Err(err) => return Err(err),
        };
        if mark.format != 1 {
            return Err(VaultError::NewerVersion);
        }
        let mut versions = Vec::new();
        for entry in vault.list() {
            if entry.path.is_within(&name(VERSIONS)?) && entry.path.file_name() == "info.json" {
                let info: VersionInfo =
                    serde_json::from_reader(vault.open(&entry.path)?).map_err(io::Error::from)?;
                versions.push(info);
            }
        }
        versions.sort_by_key(|v| std::cmp::Reverse(v.made));
        Ok(Self { vault, versions, piece_size: PIECE })
    }

    /// The vault it is kept in, for its name, encryption type and password.
    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// The same, to change the password or recovery code.
    pub fn vault_mut(&mut self) -> &mut Vault {
        &mut self.vault
    }

    /// Every version, newest first.
    pub fn versions(&self) -> &[VersionInfo] {
        &self.versions
    }

    /// Backs up `sources` as a new version.
    ///
    /// A file is only read if it's new, or if its size or time has changed.
    /// One that can't be read stays as it was in the version before. `progress`
    /// is called often; return `false` from it to stop. The next run uses what
    /// was stored until then.
    pub fn run(
        &mut self,
        sources: &[PathBuf],
        pc: &str,
        now: u64,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<RunReport> {
        let stopped = || Ok(RunReport { version: None, tried: None });
        let was_interrupted = self.vault.contains(&name(UNFINISHED)?);
        let known = self.known(was_interrupted)?;
        let plan = self.plan(sources, &known)?;
        let Plan { mut version, mut jobs, mut skipped } = plan;

        let mut so_far = Progress { done: 0, total: jobs.iter().map(|job| job.size).sum() };
        if !progress(so_far) {
            return stopped();
        }
        // While this is there, some pieces may belong to no version.
        if !was_interrupted && !jobs.is_empty() {
            self.save_unfinished(&Version::default(), now)?;
        }

        if !reuse_moved(&mut jobs, &known, &mut version, &mut so_far, progress) {
            return stopped();
        }

        let mut count_read = |n| {
            so_far.done += n;
            progress(so_far)
        };
        let mut packer = Packer::new(jobs, self.piece_size, &mut count_read);
        let (mut new_bytes, mut unsaved, mut number) = (0, 0, 0);
        while !packer.is_done() {
            let id = self.new_piece(now, &mut number)?;
            packer.next_piece(version.piece(&id));
            let size = match self.vault.add(&piece_path(&id)?, &mut packer, Some(now), false) {
                Ok(size) => size,
                Err(err) => {
                    // Keep what is complete. This can fail too, for example if
                    // the drive was unplugged, and then the first error counts.
                    let _ = self.save_unfinished(&version, now);
                    return if packer.stopped { stopped() } else { Err(err) };
                }
            };
            if size == 0 {
                // None of the files that were left could be read.
                self.vault.remove(&piece_path(&id)?)?;
            }
            for Stored { path, modified, size, hash, parts } in packer.stored.drain(..) {
                version.files.insert(path, Record { size, modified, hash, parts });
            }
            new_bytes += size;
            unsaved += size;
            if unsaved >= SAVE_EVERY && !packer.is_done() {
                self.save_unfinished(&version, now)?;
                unsaved = 0;
            }
        }
        for (job, why) in packer.failed {
            let why = keep_earlier(&job.path, &known, &mut version, why);
            skipped.push((job.local, why));
        }

        let info = self.save_version(&version, pc, now, new_bytes, &skipped)?;
        if self.vault.contains(&name(UNFINISHED)?) {
            self.vault.remove(&name(UNFINISHED)?)?;
        }
        if was_interrupted {
            self.sweep()?;
        }
        let tried = self.try_one(&version, now)?;
        Ok(RunReport { version: Some(info), tried })
    }

    /// The files and folders in a version, sorted by name.
    pub fn files(&self, made: u64) -> Result<Vec<Entry>> {
        let version = self.list_of(made)?;
        let folders = version.folders.into_iter().map(|path| Entry {
            path,
            folder: true,
            size: 0,
            modified: None,
        });
        let files = version.files.into_iter().map(|(path, record)| Entry {
            path,
            folder: false,
            size: record.size,
            modified: record.modified.at.map(|n| n / 1_000_000_000),
        });
        let mut all: Vec<Entry> = folders.chain(files).collect();
        all.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(all)
    }

    /// Restores a file, a folder, or everything (`None`) into a new folder
    /// inside `into`. Nothing that is already there is touched.
    pub fn restore(
        &self,
        made: u64,
        what: Option<&VaultPath>,
        into: &Path,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<RestoreReport> {
        let version = self.list_of(made)?;
        let wanted = |path: &VaultPath| what.is_none_or(|what| path.is_within(what));
        let files: Vec<_> = version.files.iter().filter(|(path, _)| wanted(path)).collect();
        let folders: Vec<_> = version.folders.iter().filter(|path| wanted(path)).collect();
        if let (Some(what), true, true) = (what, files.is_empty(), folders.is_empty()) {
            return Err(VaultError::NotFound(what.to_string()));
        }

        let folder = local::unused(&into.join(RESTORE_FOLDER))?;
        fs::create_dir(&folder)?;
        for path in folders {
            fs::create_dir_all(folder.join(path.to_local()))?;
        }
        let mut report = RestoreReport { folder: folder.clone(), ..Default::default() };
        let mut reader = Reader::new(self, &version, &files, progress);
        for (path, record) in in_piece_order(files) {
            let result = restore_file(&mut reader, record, &folder.join(path.to_local()));
            if reader.stopped {
                report.stopped = true;
                break;
            }
            match result {
                Ok(()) => {
                    report.restored += 1;
                    report.bytes += record.size;
                }
                // Every other file would fail the same way.
                Err(err) if err.kind() == io::ErrorKind::StorageFull => return Err(err.into()),
                Err(err) => report.failed.push((path.clone(), err.to_string())),
            }
        }
        Ok(report)
    }

    /// Reads everything in a version and compares it with what was backed up.
    pub fn check(
        &mut self,
        made: u64,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<CheckReport> {
        let version = self.list_of(made)?;
        let files: Vec<_> = version.files.iter().collect();
        let mut report = CheckReport::default();
        let mut reader = Reader::new(self, &version, &files, progress);
        for (path, record) in in_piece_order(files) {
            let result = reader.copy(record, &mut io::sink());
            if reader.stopped {
                report.stopped = true;
                break;
            }
            match result {
                Ok(()) => report.intact += 1,
                Err(_) => report.damaged.push(path.clone()),
            }
        }
        self.remember_damaged(&version, &report.damaged)?;
        Ok(report)
    }

    /// Removes a version, and the contents that no other version needs.
    pub fn remove_version(&mut self, made: u64) -> Result<()> {
        self.vault.remove(&name(&format!("{VERSIONS}/{made}"))?)?;
        self.versions.retain(|v| v.made != made);
        self.sweep()
    }

    /// Makes pieces smaller, so that tests don't need gigabytes.
    #[doc(hidden)]
    pub fn set_piece_size(&mut self, bytes: u64) {
        self.piece_size = bytes;
    }

    fn list_of(&self, made: u64) -> Result<Version> {
        self.read_list(&version_path(made, "list")?)
    }

    fn read_list(&self, path: &VaultPath) -> Result<Version> {
        Version::from_reader(self.vault.open(path)?)
            .map_err(|_| VaultError::DamagedFile(path.to_string()))
    }

    fn save_unfinished(&mut self, version: &Version, now: u64) -> Result<()> {
        self.vault.add(&name(UNFINISHED)?, &version.to_bytes()?[..], Some(now), true)?;
        Ok(())
    }

    /// What is stored already: the newest version, with what an interrupted
    /// run added. Leaves out files that are known to be damaged.
    fn known(&self, was_interrupted: bool) -> Result<Version> {
        // A list that can't be read only means that more is stored again.
        let newest = self.versions.first().and_then(|v| self.list_of(v.made).ok());
        let mut lists = Vec::from_iter(newest);
        if was_interrupted {
            lists.extend(self.read_list(&name(UNFINISHED)?).ok());
        }
        let damaged: HashSet<String> = self.damaged()?.into_iter().collect();
        let pieces = name(PIECES)?;
        let there: HashSet<String> = self
            .vault
            .list()
            .iter()
            .filter(|e| !e.folder && e.path.is_within(&pieces))
            .map(|e| e.path.file_name().to_owned())
            .filter(|id| !damaged.contains(id))
            .collect();
        let mut known = Version::default();
        for list in lists {
            for (path, record) in &list.files {
                if list.pieces_of(record).all(|id| there.contains(id)) {
                    known.take(path.clone(), record, &list);
                }
            }
            known.folders.extend(list.folders);
            for source in list.sources {
                if !known.sources.contains(&source) {
                    known.sources.push(source);
                }
            }
        }
        Ok(known)
    }

    /// Pieces that couldn't be read when they were last checked.
    fn damaged(&self) -> Result<Vec<String>> {
        match self.vault.open(&name(DAMAGED)?) {
            Ok(file) => Ok(serde_json::from_reader(file).map_err(io::Error::from)?),
            Err(VaultError::NotFound(_)) => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    /// Makes the next run store these files again.
    fn remember_damaged(&mut self, version: &Version, files: &[VaultPath]) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let mut damaged: BTreeSet<String> = self.damaged()?.into_iter().collect();
        for record in files.iter().filter_map(|path| version.files.get(path)) {
            damaged.extend(version.pieces_of(record).map(str::to_owned));
        }
        let bytes = serde_json::to_vec(&damaged).map_err(io::Error::from)?;
        self.vault.add(&name(DAMAGED)?, &bytes[..], None, true)?;
        Ok(())
    }

    /// An unused name for a new piece.
    fn new_piece(&self, now: u64, number: &mut u32) -> Result<String> {
        loop {
            *number += 1;
            let id = format!("{now}-{number:05}");
            if !self.vault.contains(&piece_path(&id)?) {
                return Ok(id);
            }
        }
    }

    /// Looks at every file and decides what has to be read.
    fn plan(&self, sources: &[PathBuf], known: &Version) -> Result<Plan> {
        let own = [fs::canonicalize(self.vault.folder())?];
        let mut plan = Plan::default();
        let mut found_any = false;
        for (source, folder) in name_sources(sources, &known.sources) {
            match local::walk(&folder, &own) {
                Ok(found) => {
                    found_any = true;
                    for (local, why) in found.skipped {
                        // A folder that can't be opened. Links have nothing to keep.
                        let is_folder = fs::symlink_metadata(&local).is_ok_and(|m| m.is_dir());
                        let path = vault_path(&local, &source.name, &folder);
                        let why = match path.filter(|_| is_folder) {
                            Some(path) => plan.keep_folder(&path, known, why),
                            None => why,
                        };
                        plan.skipped.push((local, why));
                    }
                    for (local, is_folder) in found.all {
                        plan.look_at(local, is_folder, &source.name, &folder, known);
                    }
                }
                // For example an external drive that isn't connected.
                Err(err) => {
                    let why = plan.keep_folder(&source.name, known, err.to_string());
                    plan.skipped.push((folder, why));
                }
            }
            plan.version.sources.push(source);
        }
        match plan.skipped.first() {
            Some((path, _)) if !found_any => Err(VaultError::NotFound(path.display().to_string())),
            _ => Ok(plan),
        }
    }

    /// Stores the list of files, and after it the info that makes it count.
    fn save_version(
        &mut self,
        version: &Version,
        pc: &str,
        now: u64,
        new_bytes: u64,
        skipped: &[(PathBuf, String)],
    ) -> Result<VersionInfo> {
        // The clock may have been set back, and names have to differ.
        let made = self.versions.first().map_or(now, |v| now.max(v.made + 1));
        let info = VersionInfo {
            made,
            pc: pc.to_owned(),
            sources: version.sources.iter().map(|s| s.path.clone()).collect(),
            files: version.files.len() as u64,
            bytes: version.files.values().map(|f| f.size).sum(),
            new_bytes,
            skipped: skipped.len() as u64,
            skipped_list: skipped
                .iter()
                .take(LISTED_SKIPPED)
                .map(|(path, why)| (path.display().to_string(), why.clone()))
                .collect(),
        };
        // A list without info is left from a run that ended here.
        self.vault.add(&version_path(made, "list")?, &version.to_bytes()?[..], Some(now), true)?;
        let bytes = serde_json::to_vec(&info).map_err(io::Error::from)?;
        self.vault.add(&version_path(made, "info.json")?, &bytes[..], Some(now), false)?;
        self.versions.insert(0, info.clone());
        Ok(info)
    }

    /// Reads one file back, a different one each time, and compares it.
    fn try_one(&mut self, version: &Version, now: u64) -> Result<Option<Tried>> {
        let small: Vec<_> =
            version.files.iter().filter(|(_, f)| f.size > 0 && f.size <= PIECE).collect();
        let Some(pick) =
            usize::try_from(now.wrapping_mul(7919)).unwrap_or(0).checked_rem(small.len())
        else {
            return Ok(None);
        };
        let (path, record) = small[pick];
        let mut always = |_| true;
        let read = Reader::new(self, version, &[], &mut always).copy(record, &mut io::sink());
        let tried = Tried { path: path.clone(), intact: read.is_ok() };
        if !tried.intact {
            self.remember_damaged(version, std::slice::from_ref(path))?;
        }
        Ok(Some(tried))
    }

    /// Removes pieces that no version uses. If a list can't be read, nothing
    /// is removed, because its pieces can't be told from unused ones.
    fn sweep(&mut self) -> Result<()> {
        let mut used = HashSet::new();
        for info in &self.versions {
            used.extend(self.list_of(info.made)?.pieces);
        }
        let unfinished = name(UNFINISHED)?;
        if self.vault.contains(&unfinished) {
            used.extend(self.read_list(&unfinished)?.pieces);
        }
        let pieces = name(PIECES)?;
        let unused: Vec<VaultPath> = self
            .vault
            .list()
            .into_iter()
            .filter(|e| {
                !e.folder && e.path.is_within(&pieces) && !used.contains(e.path.file_name())
            })
            .map(|e| e.path)
            .collect();
        for path in unused {
            self.vault.remove(&path)?;
        }
        Ok(())
    }
}

/// A file, or a folder with everything in it, as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// Its full name, with folders.
    pub path: VaultPath,
    /// Its own name.
    pub name: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// Size in bytes. For a folder, everything in it.
    pub size: u64,
    /// Number of files in a folder and its folders. 1 for a file.
    pub files: u64,
}

/// What is directly in a folder, or at the top (`None`). Folders come first.
pub fn in_folder(entries: &[Entry], folder: Option<&VaultPath>) -> Vec<Row> {
    let start = folder.map_or(0, |folder| folder.as_str().len() + 1);
    let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
    for entry in entries {
        let text = entry.path.as_str();
        let inside = folder.is_none_or(|folder| entry.path.is_within(folder));
        if !inside || text.len() <= start {
            continue;
        }
        let name = text[start..].split('/').next().unwrap_or_default();
        let deeper = text.len() > start + name.len();
        let Ok(path) = VaultPath::new(&text[..start + name.len()]) else { continue };
        let row = rows.entry(name).or_insert_with(|| Row {
            path,
            name: name.to_owned(),
            folder: deeper || entry.folder,
            size: 0,
            files: 0,
        });
        row.size += entry.size;
        row.files += u64::from(!entry.folder);
    }
    let mut rows: Vec<Row> = rows.into_values().collect();
    rows.sort_by_key(|row| (!row.folder, row.name.to_lowercase()));
    rows
}

#[derive(Default)]
struct Plan {
    version: Version,
    jobs: Vec<Job>,
    skipped: Vec<(PathBuf, String)>,
}

impl Plan {
    /// Takes over what hasn't changed, and lists the rest as jobs.
    fn look_at(
        &mut self,
        local: PathBuf,
        is_folder: bool,
        source: &VaultPath,
        source_folder: &Path,
        known: &Version,
    ) {
        let Some(path) = vault_path(&local, source, source_folder) else {
            self.skipped.push((local, "its name can't be stored".into()));
            return;
        };
        if is_folder {
            self.version.folders.insert(path);
            return;
        }
        let meta = match fs::symlink_metadata(&local) {
            Ok(meta) => meta,
            Err(err) => {
                let why = keep_earlier(&path, known, &mut self.version, err.to_string());
                self.skipped.push((local, why));
                return;
            }
        };
        let modified = Modified::of(&meta);
        match known.files.get(&path) {
            Some(old) if old.size == meta.len() && old.modified.proves_same(modified) => {
                self.version.take(path, old, known);
            }
            _ if only_in_cloud(&meta) => {
                let why = "it's only in the cloud, not on this PC".to_owned();
                let why = keep_earlier(&path, known, &mut self.version, why);
                self.skipped.push((local, why));
            }
            _ if meta.len() == 0 => {
                let (hash, parts) = (hash_of_nothing(), Vec::new());
                self.version.files.insert(path, Record { size: 0, modified, hash, parts });
            }
            _ => self.jobs.push(Job { path, local, size: meta.len(), modified }),
        }
    }

    /// Keeps everything in a folder that can't be read now.
    fn keep_folder(&mut self, folder: &VaultPath, known: &Version, why: String) -> String {
        let mut kept = false;
        for (path, record) in known.files.iter().filter(|(path, _)| path.is_within(folder)) {
            self.version.take(path.clone(), record, known);
            kept = true;
        }
        let folders = known.folders.iter().filter(|path| path.is_within(folder));
        self.version.folders.extend(folders.cloned());
        if kept { kept_earlier(&why) } else { why }
    }
}

fn kept_earlier(why: &str) -> String {
    format!("{why} (kept as it was in the last backup)")
}

/// A file that can't be read now stays as it was, if it was backed up before.
fn keep_earlier(path: &VaultPath, known: &Version, version: &mut Version, why: String) -> String {
    let Some(old) = known.files.get(path) else { return why };
    version.take(path.clone(), old, known);
    kept_earlier(&why)
}

/// Finds files that were only moved, renamed or saved without a change. Reading
/// them on the PC is much faster than writing them to a USB stick again.
/// Returns `false` if it was stopped.
fn reuse_moved(
    jobs: &mut Vec<Job>,
    known: &Version,
    version: &mut Version,
    so_far: &mut Progress,
    progress: &mut dyn FnMut(Progress) -> bool,
) -> bool {
    let mut by_size: HashMap<u64, Vec<&Record>> = HashMap::new();
    for record in known.files.values() {
        by_size.entry(record.size).or_default().push(record);
    }
    let mut stopped = false;
    jobs.retain(|job| {
        let Some(similar) = by_size.get(&job.size).filter(|_| !stopped) else { return true };
        let start = so_far.done;
        let mut count = |n| {
            so_far.done += n;
            stopped = !progress(*so_far);
            !stopped
        };
        let read = File::open(&job.local)
            .and_then(|mut file| copy_hashed(&mut file, &mut io::sink(), &mut count));
        let same = read.ok().and_then(|(hash, _)| similar.iter().find(|r| r.hash == hash));
        let Some(same) = same else {
            // It has to be read again to store it.
            so_far.total += so_far.done - start;
            return true;
        };
        version.take(
            job.path.clone(),
            &Record { modified: job.modified, ..(*same).clone() },
            known,
        );
        false
    });
    !stopped
}

/// Reads files out of their pieces. Keeps the last piece open, because files
/// next to each other are usually in the same one.
struct Reader<'a> {
    backup: &'a Backup,
    version: &'a Version,
    piece: Option<OpenPiece>,
    so_far: Progress,
    progress: &'a mut dyn FnMut(Progress) -> bool,
    /// Whether `progress` asked to stop.
    stopped: bool,
}

struct OpenPiece {
    number: u32,
    at: u64,
    content: hu_vault::FileReader,
}

impl<'a> Reader<'a> {
    fn new(
        backup: &'a Backup,
        version: &'a Version,
        files: &[(&VaultPath, &Record)],
        progress: &'a mut dyn FnMut(Progress) -> bool,
    ) -> Self {
        let total = files.iter().map(|(_, record)| record.size).sum();
        let so_far = Progress { done: 0, total };
        Self { backup, version, piece: None, so_far, progress, stopped: false }
    }

    /// Copies a whole file and compares it with what was backed up.
    fn copy(&mut self, record: &Record, out: &mut impl io::Write) -> io::Result<()> {
        let end = self.so_far.done + record.size;
        let result = self.copy_parts(record, out);
        self.so_far.done = end;
        result
    }

    fn copy_parts(&mut self, record: &Record, out: &mut impl io::Write) -> io::Result<()> {
        use sha2::{Digest as _, Sha256};
        let mut hash = Sha256::new();
        let mut buf = vec![0; 64 * 1024];
        for part in &record.parts {
            let mut left = part.2;
            self.go_to(part.0, part.1)?;
            while left > 0 {
                let Some(piece) = &mut self.piece else {
                    return Err(io::ErrorKind::NotFound.into());
                };
                let want = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
                piece.content.read_exact(&mut buf[..want])?;
                piece.at += want as u64;
                left -= want as u64;
                hash.update(&buf[..want]);
                out.write_all(&buf[..want])?;
                self.so_far.done += want as u64;
                if !(self.progress)(self.so_far) {
                    self.stopped = true;
                    return Err(io::Error::other("stopped"));
                }
            }
        }
        if hash.finalize()[..] == record.hash {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidData, "it isn't what was backed up"))
        }
    }

    /// Gets a piece ready to read at `at`.
    fn go_to(&mut self, number: u32, at: u64) -> io::Result<()> {
        let mut piece = match self.piece.take() {
            Some(open) if open.number == number && open.at <= at => open,
            _ => {
                let path = piece_path(&self.version.pieces[number as usize]);
                let content = path
                    .and_then(|path| self.backup.vault.open(&path))
                    .map_err(io::Error::other)?;
                OpenPiece { number, at: 0, content }
            }
        };
        let skip = at - piece.at;
        if io::copy(&mut piece.content.by_ref().take(skip), &mut io::sink())? != skip {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        piece.at = at;
        self.piece = Some(piece);
        Ok(())
    }
}

fn restore_file(reader: &mut Reader<'_>, record: &Record, wanted: &Path) -> io::Result<()> {
    if let Some(parent) = wanted.parent() {
        fs::create_dir_all(parent)?;
    }
    // Two names can be the same one here, on Windows for example `a` and `A`.
    let target = local::unused(wanted).map_err(io::Error::other)?;
    let mut out = File::create_new(&target)?;
    let result = reader.copy(record, &mut out);
    if let (Ok(()), Some(modified)) = (&result, record.modified.at) {
        // The content counts. Some drives can't store every time.
        let _ = out.set_modified(UNIX_EPOCH + Duration::from_nanos(modified));
    }
    drop(out);
    if result.is_err() {
        let _ = fs::remove_file(&target);
    }
    result
}

/// Sorted by where files are stored, so that every piece is read once.
fn in_piece_order<'a>(
    mut files: Vec<(&'a VaultPath, &'a Record)>,
) -> Vec<(&'a VaultPath, &'a Record)> {
    files.sort_by_key(|(_, record)| record.parts.first().map(|p| (p.0, p.1)));
    files
}

/// Gives every source a name of its own. A folder that was backed up before
/// keeps its name, so that its unchanged files are recognised.
fn name_sources(sources: &[PathBuf], known: &[Source]) -> Vec<(Source, PathBuf)> {
    let mut taken: BTreeMap<String, String> =
        known.iter().map(|s| (s.name.to_string().to_lowercase(), s.path.clone())).collect();
    let mut named: Vec<(Source, PathBuf)> = Vec::new();
    for folder in sources {
        let path = folder.display().to_string();
        if named.iter().any(|(source, _)| source.path == path) {
            continue;
        }
        let name = known.iter().find(|s| s.path == path).map(|s| s.name.clone()).or_else(|| {
            let wanted = folder
                .file_name()
                .and_then(|n| local::to_vault(Path::new(n)))
                .map_or_else(|| "Files".to_owned(), |n| n.to_string());
            (1..1000)
                .map(|n| if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") })
                .find(|name| !taken.contains_key(&name.to_lowercase()))
                .and_then(|name| VaultPath::new(&name).ok())
        });
        if let Some(name) = name {
            taken.insert(name.to_string().to_lowercase(), path.clone());
            named.push((Source { name, path }, folder.clone()));
        }
    }
    named
}

/// What a file in a source is called in the backup.
fn vault_path(local: &Path, source: &VaultPath, source_folder: &Path) -> Option<VaultPath> {
    let rest = local.strip_prefix(source_folder).ok()?;
    if rest.as_os_str().is_empty() {
        return Some(source.clone());
    }
    local::to_vault(rest)?.inside(source).ok()
}

/// Reading a file that a sync app keeps online would download it.
#[cfg(windows)]
fn only_in_cloud(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const RECALL_ON_OPEN: u32 = 0x0004_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    meta.file_attributes() & (RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(not(windows))]
fn only_in_cloud(_: &fs::Metadata) -> bool {
    false
}

fn name(text: &str) -> Result<VaultPath> {
    VaultPath::new(text)
}

fn piece_path(id: &str) -> Result<VaultPath> {
    name(&format!("{PIECES}/{id}"))
}

fn version_path(made: u64, file: &str) -> Result<VaultPath> {
    name(&format!("{VERSIONS}/{made}/{file}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_keep_their_names_and_never_share_one() {
        let known = [Source { name: name("Documents").unwrap(), path: "/a/Documents".into() }];
        let sources = ["/b/documents", "/a/Documents", "/b/documents", "/"].map(PathBuf::from);
        let named = name_sources(&sources, &known);
        let names: Vec<_> = named.iter().map(|(s, _)| s.name.as_str()).collect();
        assert_eq!(names, ["documents (2)", "Documents", "Files"]);
    }

    #[test]
    fn a_folder_lists_what_is_directly_in_it() {
        let entry = |path: &str, size: u64| Entry {
            path: name(path).unwrap(),
            folder: size == 0,
            size,
            modified: None,
        };
        let entries = [
            entry("Docs", 0),
            entry("Docs/a.txt", 3),
            entry("Docs/Old", 0),
            entry("Docs/Old/b.txt", 4),
            entry("Docs/Old/c/d.txt", 5),
            entry("Docs 2/e.txt", 6),
            entry("Z.txt", 7),
        ];
        let rows = |folder: Option<&str>| {
            let folder = folder.map(|f| name(f).unwrap());
            in_folder(&entries, folder.as_ref())
                .into_iter()
                .map(|r| (r.path.to_string(), r.folder, r.size, r.files))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(None),
            [
                ("Docs".into(), true, 12, 3),
                ("Docs 2".into(), true, 6, 1),
                ("Z.txt".into(), false, 7, 1)
            ]
        );
        assert_eq!(
            rows(Some("Docs")),
            [("Docs/Old".into(), true, 9, 2), ("Docs/a.txt".into(), false, 3, 1)]
        );
        assert_eq!(rows(Some("Z.txt")), []);
    }
}

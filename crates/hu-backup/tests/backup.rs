//! Whole backups, in temporary folders only.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use hu_backup::{Backup, Error, Progress, RunReport, VaultPath, VersionInfo};
use hu_vault::{
    NewMethod, NewVault, Secret, Vault,
    crypto::{Cipher, kdf::KdfParams},
    trust::MemoryTrustStore,
};
use proptest::prelude::*;
use tempfile::TempDir;

const NOW: u64 = 1_800_000_000;
const PASSWORD: &str = "otter-lamp-gravel-sunday";
/// Small enough that a few files fill several.
const PIECE: u64 = 10_000;

struct Pc {
    dir: TempDir,
    trust: MemoryTrustStore,
}

impl Pc {
    fn new() -> Self {
        Self::in_folder(tempfile::tempdir().unwrap())
    }

    /// For a test that needs links. FAT32 and exFAT can't hold them, and CI
    /// runs these tests with the temporary folder on both, so this stays on
    /// the disk of the build.
    #[cfg(unix)]
    fn with_links() -> Self {
        Self::in_folder(tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap())
    }

    fn in_folder(dir: TempDir) -> Self {
        let pc = Self { dir, trust: MemoryTrustStore::default() };
        pc.write("Documents/letter.txt", b"Dear Mr Winter");
        pc.write("Documents/empty.txt", b"");
        pc.write("Documents/Taxes/2026.pdf", &noise(1, 25_000));
        pc.write("Pictures/cat.jpg", &noise(2, 9_000));
        pc.write("Pictures/Zo\u{eb}.jpg", &noise(3, 3_000));
        fs::create_dir_all(pc.path("Pictures/Nothing yet")).unwrap();
        pc
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join("pc").join(name)
    }

    fn write(&self, name: &str, content: &[u8]) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn sources(&self) -> Vec<PathBuf> {
        vec![self.path("Documents"), self.path("Pictures")]
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("Huter Backup")
    }

    fn create(&self) -> Backup {
        let new = NewVault {
            name: "My PC",
            cipher: Cipher::default(),
            method: NewMethod::Password { password: PASSWORD },
            kdf: KdfParams::MINIMUM,
        };
        let mut backup = Backup::create(&self.folder(), &new, &self.trust, NOW).unwrap().backup;
        backup.set_piece_size(PIECE);
        backup
    }

    fn open(&self) -> Backup {
        let secret = Secret::Password(PASSWORD);
        let vault = Vault::unlock(&self.folder(), &secret, None, &self.trust, NOW).unwrap();
        let mut backup = Backup::open(vault).unwrap();
        backup.set_piece_size(PIECE);
        backup
    }

    /// Everything under a folder of the PC: `None` for folders.
    fn snapshot(&self, name: &str) -> Snapshot {
        snapshot(&self.path(name))
    }
}

type Snapshot = BTreeMap<String, Option<(Vec<u8>, SystemTime)>>;

fn snapshot(root: &Path) -> Snapshot {
    let mut all = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            if path.is_dir() {
                all.insert(name, None);
                todo.push(path);
            } else {
                let time = fs::metadata(&path).unwrap().modified().unwrap();
                all.insert(name, Some((fs::read(&path).unwrap(), time)));
            }
        }
    }
    all
}

/// Content that is the same every time but doesn't repeat.
fn noise(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    std::iter::repeat_with(|| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.to_le_bytes()[3]
    })
    .take(len)
    .collect()
}

fn run_at(backup: &mut Backup, sources: &[PathBuf], now: u64) -> RunReport {
    backup.run(sources, "Study PC", now, &mut |_| true).unwrap()
}

fn run(backup: &mut Backup, sources: &[PathBuf], now: u64) -> VersionInfo {
    let report = run_at(backup, sources, now);
    assert!(report.tried.is_none_or(|t| t.intact));
    report.version.unwrap()
}

fn restore(backup: &Backup, made: u64, what: Option<&str>) -> (Snapshot, TempDir) {
    let into = tempfile::tempdir().unwrap();
    let what = what.map(|w| VaultPath::new(w).unwrap());
    let report = backup.restore(made, what.as_ref(), into.path(), &mut |_| true).unwrap();
    assert_eq!(report.failed, []);
    assert!(!report.stopped);
    (snapshot(&report.folder), into)
}

fn vault_files(backup: &Backup, folder: &str) -> Vec<VaultPath> {
    let folder = VaultPath::new(folder).unwrap();
    let all = backup.vault().list().into_iter().filter(|e| !e.folder && e.path.is_within(&folder));
    all.map(|e| e.path).collect()
}

/// The encrypted files on the drive, largest first.
fn stored_files(pc: &Pc) -> Vec<PathBuf> {
    let mut all: Vec<_> = snapshot(&pc.folder().join("files"))
        .into_iter()
        .filter_map(|(name, file)| Some((file?.0.len(), pc.folder().join("files").join(name))))
        .collect();
    all.sort();
    all.into_iter().rev().map(|(_, path)| path).collect()
}

#[test]
fn a_backup_restores_byte_for_byte_on_another_day() {
    let pc = Pc::new();
    let made = run(&mut pc.create(), &pc.sources(), NOW).made;

    let backup = pc.open();
    assert_eq!(backup.versions().len(), 1);
    let info = &backup.versions()[0];
    assert_eq!((info.files, info.bytes, info.new_bytes), (5, 37_014, 37_014));
    assert_eq!((info.pc.as_str(), info.skipped), ("Study PC", 0));

    let (restored, _keep) = restore(&backup, made, None);
    assert_eq!(restored, pc.snapshot(""));
}

#[test]
fn unchanged_files_are_neither_stored_nor_read_again() {
    let pc = Pc::new();
    for file in ["Documents/letter.txt", "Documents/Taxes/2026.pdf", "Pictures/cat.jpg"] {
        let file = fs::File::options().append(true).open(pc.path(file)).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
    }
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    let before = vault_files(&backup, "pieces");

    // The other files were changed so recently that they are compared again.
    let mut read = 0;
    let mut progress = |p: Progress| {
        read = p.done;
        true
    };
    let second = backup.run(&pc.sources(), "PC", NOW + 60, &mut progress).unwrap();
    let second = second.version.unwrap();
    assert_eq!((second.files, second.new_bytes, read), (5, 0, 3_000));
    assert_eq!(vault_files(&backup, "pieces"), before);

    pc.write("Documents/letter.txt", b"Dear Mrs Winter");
    let third = run(&mut backup, &pc.sources(), NOW + 120);
    assert_eq!((third.files, third.new_bytes), (5, 15));
}

#[test]
fn moved_and_touched_files_are_not_stored_again() {
    let pc = Pc::new();
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    fs::create_dir(pc.path("Pictures/Pets")).unwrap();
    fs::rename(pc.path("Pictures/cat.jpg"), pc.path("Pictures/Pets/Mia.jpg")).unwrap();
    pc.write("Documents/Taxes/2026.pdf", &noise(1, 25_000));
    let later = SystemTime::now() + Duration::from_secs(100);
    let touched = fs::File::options().append(true).open(pc.path("Documents/Taxes/2026.pdf"));
    touched.unwrap().set_modified(later).unwrap();
    // The same size as before, but something else.
    pc.write("Documents/letter.txt", b"Dear Ms Summer");

    let second = run(&mut backup, &pc.sources(), NOW + 60);
    assert_eq!(second.new_bytes, 14);
    let (restored, _keep) = restore(&backup, second.made, None);
    assert_eq!(restored, pc.snapshot(""));
}

#[test]
fn every_version_stays_as_it_was() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let first = run(&mut backup, &pc.sources(), NOW);
    let monday = pc.snapshot("");
    fs::remove_file(pc.path("Documents/Taxes/2026.pdf")).unwrap();
    pc.write("Documents/letter.txt", b"");
    pc.write("Pictures/new.jpg", &noise(9, 12_345));
    let second = run(&mut backup, &pc.sources(), NOW + 60);
    let tuesday = pc.snapshot("");

    let mut backup = reopen(backup, &pc);
    assert_eq!(restore(&backup, first.made, None).0, monday);
    assert_eq!(restore(&backup, second.made, None).0, tuesday);

    backup.remove_version(first.made).unwrap();
    assert_eq!(backup.versions(), std::slice::from_ref(&second));
    assert_eq!(restore(&backup, second.made, None).0, tuesday);
    let mut backup = reopen(backup, &pc);
    assert_eq!(restore(&backup, second.made, None).0, tuesday);

    // With the last version, all contents go too.
    backup.remove_version(second.made).unwrap();
    assert_eq!(vault_files(&backup, "pieces"), []);
}

#[test]
fn removing_a_version_frees_its_space() {
    let pc = Pc::new();
    let mut backup = pc.create();
    pc.write("Documents/film.mp4", &noise(5, 200_000));
    let first = run(&mut backup, &pc.sources(), NOW);
    fs::remove_file(pc.path("Documents/film.mp4")).unwrap();
    run(&mut backup, &pc.sources(), NOW + 60);
    let size = || stored_files(&pc).iter().map(|f| fs::metadata(f).unwrap().len()).sum::<u64>();
    let before = size();
    backup.remove_version(first.made).unwrap();
    assert!(size() + 180_000 < before, "{} is not much less than {before}", size());
}

#[test]
fn a_single_file_or_folder_can_be_restored() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let made = run(&mut backup, &pc.sources(), NOW).made;
    let (one, _keep) = restore(&backup, made, Some("Documents/letter.txt"));
    assert_eq!(one.keys().collect::<Vec<_>>(), ["Documents", "Documents/letter.txt"]);
    let (folder, _keep) = restore(&backup, made, Some("Pictures"));
    let folder: Vec<_> = folder.keys().map(String::as_str).collect();
    assert_eq!(
        folder,
        ["Pictures", "Pictures/Nothing yet", "Pictures/Zo\u{eb}.jpg", "Pictures/cat.jpg"]
    );
    let missing = VaultPath::new("Documents/no.txt").unwrap();
    let result = backup.restore(made, Some(&missing), &pc.path(""), &mut |_| true);
    assert!(matches!(result, Err(Error::NotFound(_))));
    let names: Vec<_> =
        backup.files(made).unwrap().into_iter().map(|e| e.path.to_string()).collect();
    assert!(names.contains(&"Documents/Taxes/2026.pdf".to_owned()));
    assert_eq!(names.len(), 5 + 4);
}

#[test]
fn restoring_never_touches_what_is_there() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let made = run(&mut backup, &pc.sources(), NOW).made;
    let into = tempfile::tempdir().unwrap();
    let first = backup.restore(made, None, into.path(), &mut |_| true).unwrap();
    fs::write(first.folder.join("Documents/letter.txt"), "mine").unwrap();
    let second = backup.restore(made, None, into.path(), &mut |_| true).unwrap();
    assert_ne!(first.folder, second.folder);
    assert_eq!(fs::read(first.folder.join("Documents/letter.txt")).unwrap(), b"mine");
}

#[test]
fn a_stopped_backup_makes_no_version_and_is_continued() {
    let pc = Pc::new();
    pc.write("Documents/film.mp4", &noise(5, 100_000));
    // Stop after every possible amount of work, each time on a new backup.
    for stop_after in 0..14 {
        let _ = fs::remove_dir_all(pc.folder());
        let mut backup = pc.create();
        let mut left = stop_after;
        let mut stop = |_: Progress| {
            left -= 1;
            left >= 0
        };
        let report = backup.run(&pc.sources(), "PC", NOW, &mut stop).unwrap();
        assert!(report.version.is_none() && backup.versions().is_empty());

        let mut backup = reopen(backup, &pc);
        assert_eq!(backup.versions(), []);
        let kept = vault_files(&backup, "pieces").len() as u64;
        let info = run(&mut backup, &pc.sources(), NOW + 60);
        assert_eq!(info.files, 6);
        // At most the file it was in the middle of is read again, and a piece.
        assert!(info.new_bytes <= info.bytes);
        assert!(info.new_bytes + kept * PIECE <= info.bytes + 100_000 + PIECE);
        assert_eq!(restore(&backup, info.made, None).0, pc.snapshot(""));
        assert!(vault_files(&backup, "unfinished").is_empty());

        // Nothing is left behind that no version uses.
        let mut backup = reopen(backup, &pc);
        backup.remove_version(info.made).unwrap();
        assert_eq!(vault_files(&backup, "pieces"), []);
    }
}

#[test]
fn a_stopped_backup_doesnt_start_from_zero() {
    let pc = Pc::new();
    for n in 0..20 {
        pc.write(&format!("Documents/{n}.bin"), &noise(100 + n, 5_000));
    }
    let mut backup = pc.create();
    let report = backup.run(&pc.sources(), "PC", NOW, &mut |p| p.done < 90_000).unwrap();
    assert!(report.version.is_none());
    let info = run(&mut reopen(backup, &pc), &pc.sources(), NOW + 60);
    assert!(info.new_bytes < info.bytes - 70_000, "{} of {}", info.new_bytes, info.bytes);
}

fn reopen(backup: Backup, pc: &Pc) -> Backup {
    drop(backup);
    pc.open()
}

#[test]
fn the_drive_can_vanish_at_any_moment() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let first = run(&mut backup, &pc.sources(), NOW);
    let monday = pc.snapshot("");
    pc.write("Documents/film.mp4", &noise(5, 60_000));
    // The drive disappears while the second backup is being made.
    let away = pc.dir.path().join("unplugged");
    let mut calls = 0;
    let result = backup.run(&pc.sources(), "PC", NOW + 60, &mut |p| {
        calls += 1;
        if p.done > 70_000 && !away.exists() {
            // Windows doesn't let go of a folder with open files.
            let _ = fs::rename(pc.folder(), &away);
        }
        true
    });
    assert!(calls > 4);
    if away.exists() {
        assert!(result.is_err());
        assert!(!pc.folder().exists());
        fs::rename(&away, pc.folder()).unwrap();
    }
    drop(backup);

    let mut backup = pc.open();
    assert_eq!(restore(&backup, first.made, None).0, monday);
    let info = run(&mut backup, &pc.sources(), NOW + 120);
    assert_eq!(restore(&backup, info.made, None).0, pc.snapshot(""));
}

#[test]
fn damage_is_found_reported_and_repaired_by_the_next_backup() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let made = run(&mut backup, &pc.sources(), NOW).made;
    assert_eq!(backup.check(made, &mut |_| true).unwrap().intact, 5);
    drop(backup);
    // Flip one byte in the largest stored file, which is a full piece.
    let damaged = &stored_files(&pc)[0];
    let mut content = fs::read(damaged).unwrap();
    let middle = content.len() / 2;
    content[middle] ^= 1;
    fs::write(damaged, content).unwrap();

    let mut backup = pc.open();
    let into = tempfile::tempdir().unwrap();
    let report = backup.restore(made, None, into.path(), &mut |_| true).unwrap();
    assert!(!report.failed.is_empty() && report.restored > 0);
    // What was restored is right, and nothing wrong is left lying around.
    let (all, restored) = (pc.snapshot(""), snapshot(&report.folder));
    for (name, file) in &restored {
        assert_eq!(all.get(name), Some(file), "{name}");
    }
    for (path, _) in &report.failed {
        assert!(!restored.contains_key(path.as_str()));
    }

    let check = backup.check(made, &mut |_| true).unwrap();
    assert_eq!(check.damaged.len(), report.failed.len());
    assert_eq!(check.intact, report.restored);

    let mut backup = reopen(backup, &pc);
    let repaired = run(&mut backup, &pc.sources(), NOW + 60);
    assert!(repaired.new_bytes > 0);
    assert_eq!(backup.check(repaired.made, &mut |_| true).unwrap().damaged, []);
    assert_eq!(restore(&backup, repaired.made, None).0, all);
}

#[test]
fn a_stored_file_that_went_missing_is_stored_again() {
    let pc = Pc::new();
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    drop(backup);
    fs::remove_file(&stored_files(&pc)[0]).unwrap();
    let mut backup = pc.open();
    let made = backup.versions()[0].made;
    assert!(!backup.check(made, &mut |_| true).unwrap().damaged.is_empty());
    let info = run(&mut backup, &pc.sources(), NOW + 60);
    assert_eq!(restore(&backup, info.made, None).0, pc.snapshot(""));
}

#[test]
fn reading_one_file_back_finds_damage() {
    let pc = Pc::new();
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    drop(backup);
    for file in stored_files(&pc) {
        let mut content = fs::read(&file).unwrap();
        if content.len() > 5_000 {
            let end = content.len() - 20;
            content[1_000..end].fill(7);
            fs::write(&file, content).unwrap();
        }
    }
    let mut backup = pc.open();
    // Which file is read depends on the time. All the large ones are damaged.
    let tried: Vec<_> = (1..9)
        .filter_map(|n| run_at(&mut backup, &pc.sources(), NOW + n).tried)
        .filter(|t| !t.intact)
        .collect();
    assert!(!tried.is_empty());
}

#[test]
fn a_missing_source_keeps_its_last_backup() {
    let pc = Pc::new();
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    let pictures = pc.snapshot("Pictures");
    fs::rename(pc.path("Pictures"), pc.path("elsewhere")).unwrap();
    let info = run(&mut backup, &pc.sources(), NOW + 60);
    assert_eq!((info.files, info.skipped), (5, 1));
    assert!(info.skipped_list[0].1.contains("kept"), "{:?}", info.skipped_list);
    let (restored, keep) = restore(&backup, info.made, Some("Pictures"));
    assert_eq!(restored.len(), pictures.len() + 1);
    drop(keep);

    // Taking it off the list does leave it out.
    let info = run(&mut backup, &[pc.path("Documents")], NOW + 120);
    assert_eq!((info.files, info.skipped), (3, 0));

    let gone = [pc.path("nowhere")];
    let result = backup.run(&gone, "PC", NOW + 180, &mut |_| true);
    assert!(matches!(result, Err(Error::NotFound(_))));
    assert_eq!(backup.versions().len(), 3);
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    let pc = Pc::with_links();
    pc.write("secret/diary.txt", b"not chosen");
    std::os::unix::fs::symlink(pc.path("secret"), pc.path("Documents/link")).unwrap();
    std::os::unix::fs::symlink(pc.path("Documents"), pc.path("Documents/loop")).unwrap();
    let mut backup = pc.create();
    let info = run(&mut backup, &pc.sources(), NOW);
    assert_eq!((info.files, info.skipped), (5, 2));
}

#[test]
fn a_backup_doesnt_back_up_itself() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let everything = [pc.dir.path().to_path_buf()];
    let first = run(&mut backup, &everything, NOW);
    let second = run(&mut backup, &everything, NOW + 60);
    assert_eq!((first.files, second.files, second.new_bytes), (5, 5, 0));
}

#[test]
fn a_file_can_be_a_source_and_names_never_clash() {
    let pc = Pc::new();
    pc.write("Old/Documents/letter.txt", b"from 1998");
    let sources = [pc.path("Documents"), pc.path("Old/Documents"), pc.path("Documents/letter.txt")];
    let mut backup = pc.create();
    let info = run(&mut backup, &sources, NOW);
    let (all, _keep) = restore(&backup, info.made, None);
    assert_eq!(all["Documents (2)/letter.txt"].as_ref().unwrap().0, b"from 1998");
    assert_eq!(all["letter.txt"].as_ref().unwrap().0, b"Dear Mr Winter");
    // The next run in another order gives every source the same name.
    let sources = [pc.path("Old/Documents"), pc.path("Documents")];
    let again = run(&mut backup, &sources, NOW + 60);
    assert_eq!(again.new_bytes, 0);
    let (all, _keep) = restore(&backup, again.made, Some("Documents (2)"));
    assert_eq!(all["Documents (2)/letter.txt"].as_ref().unwrap().0, b"from 1998");
}

#[test]
fn a_clock_that_was_set_back_changes_nothing() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let first = run(&mut backup, &pc.sources(), NOW);
    pc.write("Documents/letter.txt", b"changed");
    let second = run(&mut backup, &pc.sources(), NOW - 86_400);
    let third = run(&mut backup, &pc.sources(), NOW - 86_400);
    assert!(first.made < second.made && second.made < third.made);
    let made: Vec<_> = reopen(backup, &pc).versions().iter().map(|v| v.made).collect();
    assert_eq!(made, [third.made, second.made, first.made]);
}

#[test]
fn an_ordinary_drive_is_not_a_backup() {
    let pc = Pc::new();
    let new = NewVault {
        name: "Stick",
        cipher: Cipher::default(),
        method: NewMethod::Password { password: PASSWORD },
        kdf: KdfParams::MINIMUM,
    };
    let vault = Vault::create(&pc.folder(), &new, &pc.trust, NOW).unwrap().vault;
    assert!(matches!(Backup::open(vault), Err(Error::NotAVault)));
}

#[test]
fn nothing_readable_is_on_the_drive() {
    let pc = Pc::new();
    let mut backup = pc.create();
    run(&mut backup, &pc.sources(), NOW);
    // As somebody who finds the drive sees it. While it is open, Windows
    // doesn't let anything else read its lock file.
    drop(backup);
    for (name, file) in snapshot(&pc.folder()) {
        let Some((content, _)) = file else { continue };
        for secret in ["Winter", "letter", "Taxes", "Study PC", "Documents"] {
            let found = content.windows(secret.len()).any(|w| w == secret.as_bytes());
            assert!(!found && !name.contains(secret), "{secret} can be read in {name}");
        }
    }
}

#[test]
fn a_restore_or_check_can_be_stopped() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let made = run(&mut backup, &pc.sources(), NOW).made;
    let into = tempfile::tempdir().unwrap();
    let report = backup.restore(made, None, into.path(), &mut |p| p.done < 20_000).unwrap();
    assert!(report.stopped && report.restored < 5 && report.failed.is_empty());
    let all = pc.snapshot("");
    for (name, file) in snapshot(&report.folder) {
        assert_eq!(all.get(&name), Some(&file), "{name}");
    }
    let check = backup.check(made, &mut |p| p.done < 20_000).unwrap();
    assert!(check.stopped && check.damaged.is_empty());
}

#[test]
fn progress_ends_at_the_total() {
    let pc = Pc::new();
    let mut backup = pc.create();
    let mut last = None;
    let mut remember = |p: Progress| {
        assert!(p.done <= p.total);
        last = Some(p);
        true
    };
    let made = backup.run(&pc.sources(), "PC", NOW, &mut remember).unwrap().version.unwrap().made;
    assert_eq!(last, Some(Progress { done: 37_014, total: 37_014 }));
    let into = tempfile::tempdir().unwrap();
    let mut last = None;
    backup
        .restore(made, None, into.path(), &mut |p| {
            last = Some(p);
            true
        })
        .unwrap();
    assert_eq!(last, Some(Progress { done: 37_014, total: 37_014 }));
}

#[derive(Debug, Clone)]
enum Step {
    Write(u8, u64, usize),
    Delete(u8),
    Rename(u8, u8),
    Run,
    StopAfter(u64),
    RemoveVersion(usize),
    Reopen,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let size = prop_oneof![Just(0), 1..200usize, 9_990..10_010usize, 0..45_000usize];
    let step = prop_oneof![
        5 => (0..6u8, 0..5u64, size).prop_map(|(f, seed, len)| Step::Write(f, seed, len)),
        1 => (0..6u8).prop_map(Step::Delete),
        1 => (0..6u8, 0..6u8).prop_map(|(a, b)| Step::Rename(a, b)),
        3 => Just(Step::Run),
        2 => (0..60_000u64).prop_map(Step::StopAfter),
        1 => (0..4usize).prop_map(Step::RemoveVersion),
        1 => Just(Step::Reopen),
    ];
    prop::collection::vec(step, 1..25)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, ..ProptestConfig::default() })]

    /// Whatever happens in between, every version holds what was on the PC.
    #[test]
    fn versions_always_hold_what_was_there(steps in steps()) {
        let pc = Pc::new();
        let folder = [pc.path("Pictures")];
        let file = |n: u8| pc.path(&format!("Pictures/{n}.bin"));
        let mut backup = pc.create();
        let mut expected: Vec<(u64, Snapshot)> = Vec::new();
        for (n, step) in (1..).zip(steps.iter().chain([&Step::Reopen, &Step::Run])) {
            match step {
                Step::Write(f, seed, len) => fs::write(file(*f), noise(*seed, *len)).unwrap(),
                Step::Delete(f) => drop(fs::remove_file(file(*f))),
                Step::Rename(a, b) => drop(fs::rename(file(*a), file(*b))),
                Step::Run => {
                    let made = run(&mut backup, &folder, NOW + n).made;
                    expected.push((made, pc.snapshot("Pictures")));
                }
                Step::StopAfter(bytes) => {
                    let mut go_on = |p: Progress| p.done < *bytes;
                    let report = backup.run(&folder, "PC", NOW + n, &mut go_on).unwrap();
                    if let Some(info) = report.version {
                        expected.push((info.made, pc.snapshot("Pictures")));
                    }
                }
                Step::RemoveVersion(which) if *which < expected.len() => {
                    backup.remove_version(expected.remove(*which).0).unwrap();
                }
                Step::RemoveVersion(_) => {}
                Step::Reopen => backup = reopen(backup, &pc),
            }
        }
        let made: Vec<u64> = backup.versions().iter().rev().map(|v| v.made).collect();
        prop_assert_eq!(made, expected.iter().map(|e| e.0).collect::<Vec<_>>());
        for (made, snapshot) in expected {
            let into = tempfile::tempdir().unwrap();
            let report = backup.restore(made, None, into.path(), &mut |_| true).unwrap();
            prop_assert!(report.failed.is_empty());
            prop_assert_eq!(&self::snapshot(&report.folder.join("Pictures")), &snapshot);
        }
    }
}

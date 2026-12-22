//! Restores from a backup that was made earlier, on another PC. If this fails,
//! the format has changed, and people could no longer restore their files.
//!
//! The backup in `tests/data` was made by `make_the_sample` below and holds
//! nothing private. Never remake it to get this test to pass: a new format gets
//! a new version number and a new sample next to the old one.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    fs,
    path::{Path, PathBuf},
};

use hu_backup::Backup;
use hu_vault::{
    NewMethod, NewVault, Secret, Vault,
    crypto::{Cipher, kdf::KdfParams},
    trust::MemoryTrustStore,
};

const NOW: u64 = 1_800_000_000;
const PASSWORD: &str = "sample otter lamp gravel";
const FIRST: &str = "The first version.\n";
const SECOND: &str = "The second version, which is longer.\n";
const SAME: &str = "Umlauts work too, and this file never changed.\n";

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/v1")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn a_backup_made_by_version_1_still_restores() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("Huter Backup");
    copy(&sample(), &folder);
    let trust = MemoryTrustStore::default();
    let vault = Vault::unlock(&folder, &Secret::Password(PASSWORD), None, &trust, NOW).unwrap();
    let mut backup = Backup::open(vault).unwrap();
    let made: Vec<u64> = backup.versions().iter().map(|v| v.made).collect();
    assert_eq!(made, [NOW + 60, NOW]);
    for (made, note) in [(NOW, FIRST), (NOW + 60, SECOND)] {
        let report = backup.restore(made, None, temp.path(), &mut |_| true).unwrap();
        assert_eq!((report.restored, report.failed.len()), (2, 0));
        let read = |name: &str| fs::read_to_string(report.folder.join(name)).unwrap();
        assert_eq!(read("Documents/Note.txt"), note);
        assert_eq!(read("Documents/Größe/Straße 7.txt"), SAME);
        assert!(backup.check(made, &mut |_| true).unwrap().damaged.is_empty());
    }
}

/// How the sample was made. Refuses to replace one.
#[test]
#[ignore = "only for adding a sample of a new format version"]
fn make_the_sample() {
    let temp = tempfile::tempdir().unwrap();
    let documents = temp.path().join("Documents");
    fs::create_dir_all(documents.join("Größe")).unwrap();
    fs::write(documents.join("Größe/Straße 7.txt"), SAME).unwrap();
    let new = NewVault {
        name: "Sample backup",
        cipher: Cipher::XChaCha20Poly1305,
        method: NewMethod::Password { password: PASSWORD },
        kdf: KdfParams::MINIMUM,
    };
    let trust = MemoryTrustStore::default();
    let mut backup = Backup::create(&sample(), &new, &trust, NOW).unwrap().backup;
    // The folder's place on this PC goes into the backup, so use a plain one.
    std::env::set_current_dir(temp.path()).unwrap();
    let sources = [PathBuf::from("Documents")];
    for (note, now) in [(FIRST, NOW), (SECOND, NOW + 60)] {
        fs::write(documents.join("Note.txt"), note).unwrap();
        backup.run(&sources, "SAMPLE-PC", now, &mut |_| true).unwrap();
    }
}

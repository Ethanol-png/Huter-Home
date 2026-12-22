#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;

use hu_quarantine::{Error, IfTaken, Quarantine, State};
use hu_scan::hashes::{sha256, to_hex};
use hu_scan::{Detection, Engine, Kind};
use proptest::prelude::*;
use tempfile::TempDir;

struct Setup {
    _temp: TempDir,
    quarantine: Quarantine,
    file: PathBuf,
}

const CONTENT: &[u8] = b"pretend this is bad";

fn setup() -> Setup {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(root.join("home")).unwrap();
    let file = root.join("home/bad.exe");
    fs::write(&file, CONTENT).unwrap();
    let quarantine = Quarantine::open(&root.join("quarantine")).unwrap();
    Setup { _temp: temp, quarantine, file }
}

fn why() -> Vec<Detection> {
    vec![Detection { engine: Engine::Rules, kind: Kind::Malware, rule: "r".into(), author: None }]
}

#[test]
fn a_file_goes_in_unreadable_and_comes_back_unchanged() {
    let Setup { _temp, quarantine, file } = setup();
    let item = quarantine.add(&file, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    assert!(!file.exists());
    for entry in fs::read_dir(quarantine.folder().join(item.id.to_string())).unwrap() {
        let stored = fs::read(entry.unwrap().path()).unwrap();
        assert!(!stored.windows(7).any(|w| w == b"pretend"), "readable in quarantine");
    }

    // As after a restart.
    let quarantine = Quarantine::open(quarantine.folder()).unwrap();
    assert_eq!(quarantine.items().unwrap(), [(item.clone(), State::Held)]);
    assert_eq!(quarantine.restore(item.id, IfTaken::Stop).unwrap(), file);
    assert_eq!(fs::read(&file).unwrap(), CONTENT);
    assert!(quarantine.items().unwrap().is_empty());
    assert!(matches!(quarantine.restore(item.id, IfTaken::Stop), Err(Error::Unknown)));
}

#[test]
fn a_file_that_changed_since_the_scan_is_left_alone() {
    let Setup { _temp, quarantine, file } = setup();
    let result = quarantine.add(&file, &to_hex(&sha256(b"something else")), &why());
    assert!(matches!(result, Err(Error::Changed)), "{result:?}");
    assert_eq!(fs::read(&file).unwrap(), CONTENT);
    assert!(quarantine.items().unwrap().is_empty());
}

#[test]
fn a_new_file_in_the_old_place_is_never_replaced() {
    let Setup { _temp, quarantine, file } = setup();
    let item = quarantine.add(&file, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    fs::write(&file, "new").unwrap();
    assert!(matches!(quarantine.restore(item.id, IfTaken::Stop), Err(Error::Taken)));
    let beside = quarantine.restore(item.id, IfTaken::KeepBoth).unwrap();
    assert_eq!(beside.file_name().unwrap(), "bad (restored).exe");
    assert_eq!(fs::read(beside).unwrap(), CONTENT);
    assert_eq!(fs::read(&file).unwrap(), b"new");
}

#[test]
fn a_damaged_copy_is_noticed_and_nothing_is_written() {
    let Setup { _temp, quarantine, file } = setup();
    let item = quarantine.add(&file, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    let stored = quarantine.folder().join(item.id.to_string()).join("content.huq");
    let mut bytes = fs::read(&stored).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&stored, bytes).unwrap();
    assert!(matches!(quarantine.restore(item.id, IfTaken::Stop), Err(Error::Damaged)));
    assert!(!file.exists());
    assert_eq!(quarantine.items().unwrap().len(), 1, "it is still listed");
}

#[test]
fn a_move_that_was_cut_short_is_shown_and_can_be_taken_back() {
    let Setup { _temp, quarantine, file } = setup();
    let item = quarantine.add(&file, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    // The state after a power cut just before the original was deleted.
    fs::write(&file, CONTENT).unwrap();
    assert_eq!(quarantine.items().unwrap()[0].1, State::StillThere);
    assert_eq!(quarantine.restore(item.id, IfTaken::Stop).unwrap(), file);
    assert_eq!(fs::read(&file).unwrap(), CONTENT);
}

#[test]
fn deleting_is_for_good() {
    let Setup { _temp, quarantine, file } = setup();
    let item = quarantine.add(&file, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    quarantine.delete(item.id).unwrap();
    assert!(!quarantine.folder().join(item.id.to_string()).exists());
    assert!(matches!(quarantine.delete(item.id), Err(Error::Unknown)));
}

#[cfg(unix)]
#[test]
fn links_lead_nowhere() {
    use std::os::unix::fs::symlink;
    let Setup { _temp, quarantine, file } = setup();
    let sha = to_hex(&sha256(CONTENT));
    let link = file.with_file_name("link");
    symlink(&file, &link).unwrap();
    assert!(quarantine.add(&link, &sha, &why()).is_err());
    assert!(file.exists());

    // Someone swaps the folder for a link while the file is in quarantine.
    let item = quarantine.add(&file, &sha, &why()).unwrap();
    let home = file.parent().unwrap();
    let elsewhere = home.with_file_name("elsewhere");
    fs::remove_file(link).unwrap();
    fs::rename(home, &elsewhere).unwrap();
    symlink(&elsewhere, home).unwrap();
    assert!(matches!(quarantine.restore(item.id, IfTaken::Stop), Err(Error::FolderGone)));
    assert!(!elsewhere.join("bad.exe").exists());
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_text_survives() {
    use std::os::unix::ffi::OsStringExt;
    let Setup { _temp, quarantine, file } = setup();
    if cfg!(target_os = "macos") {
        return; // Its file system refuses such names.
    }
    let odd = file.with_file_name(std::ffi::OsString::from_vec(vec![b'a', 0xff]));
    fs::rename(&file, &odd).unwrap();
    let item = quarantine.add(&odd, &to_hex(&sha256(CONTENT)), &why()).unwrap();
    assert_eq!(quarantine.restore(item.id, IfTaken::Stop).unwrap(), odd);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn any_content_survives(content in proptest::collection::vec(any::<u8>(), 0..200_000)) {
        let Setup { _temp, quarantine, file } = setup();
        fs::write(&file, &content).unwrap();
        let item = quarantine.add(&file, &to_hex(&sha256(&content)), &why()).unwrap();
        quarantine.restore(item.id, IfTaken::Stop).unwrap();
        prop_assert_eq!(fs::read(&file).unwrap(), content);
    }
}

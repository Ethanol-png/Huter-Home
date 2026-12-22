//! Folders and shortcuts of uninstalled apps.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

mod common;

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use common::{Pc, link_folder, write};
use hu_cleaner::holding::IfTaken;
use hu_cleaner::left_behind::{LeftFolder, LeftShortcut, hold};
use hu_cleaner::{Control, SkipReason};

fn look(pc: &Pc, folder: &Path) -> Result<LeftFolder, SkipReason> {
    LeftFolder::look(folder, &pc.guard, &Control::unattended())
}

#[test]
fn a_folder_goes_as_a_whole_and_comes_back() {
    let pc = Pc::new();
    write(&pc.roaming("Paint Shop/settings.ini"), b"blue");
    write(&pc.roaming("Paint Shop/brushes/round.dat"), b"round");
    fs::create_dir_all(pc.roaming("Paint Shop/empty/inside")).unwrap();
    write(&pc.roaming("Other/keep.ini"), b"keep");
    let left = look(&pc, &pc.roaming("Paint Shop")).unwrap();
    assert_eq!((left.files(), left.bytes), (2, 9));

    let control = Control::unattended();
    let moved = hold(&[&left], &[], &pc.guard, &pc.holding, &control, SystemTime::now()).unwrap();
    assert_eq!((moved.files, moved.skipped.len()), (2, 0));
    assert!(!pc.roaming("Paint Shop").exists());
    assert!(pc.roaming("Other/keep.ini").exists());

    let restored = pc.holding.restore(moved.batch.unwrap(), None, IfTaken::Skip).unwrap();
    assert_eq!(restored.files, 2);
    assert_eq!(fs::read(pc.roaming("Paint Shop/brushes/round.dat")).unwrap(), b"round");
}

#[test]
fn shared_folders_are_refused() {
    let pc = Pc::new();
    for name in ["Microsoft/Teams", "Packages/App", "Programs", "Temp/App", "Paint"] {
        write(&pc.local(&format!("{name}/file.txt")), b"x");
    }
    for name in ["Microsoft", "Microsoft/Teams", "Packages/App", "Programs", "Temp/App"] {
        assert_eq!(look(&pc, &pc.local(name)).unwrap_err(), SkipReason::Protected, "{name}");
    }
    look(&pc, &pc.local("Paint")).unwrap();
    // The app data folder itself, the folder around it, and other places.
    for path in [pc.local(""), pc.root.join("Users/sam"), pc.root.clone(), pc.documents("")] {
        assert!(look(&pc, &path).is_err(), "{}", path.display());
    }
    assert_eq!(look(&pc, &pc.windows("System32")).unwrap_err(), SkipReason::NotAllowed);
    let program = pc.locations.program_files[0].join("App");
    write(&program.join("app.exe"), b"x");
    assert_eq!(look(&pc, &program).unwrap_err(), SkipReason::NotAllowed);
}

#[test]
fn a_folder_around_hueters_own_is_refused() {
    let pc = Pc::new();
    // The holding area of this pretend PC is in `Hueter/Holding`.
    assert_eq!(look(&pc, &pc.local("Hueter")).unwrap_err(), SkipReason::Protected);
}

#[test]
fn a_folder_with_saved_passwords_is_refused() {
    let pc = Pc::new();
    write(&pc.local("Browser/User Data/Default/Login Data"), b"passwords");
    write(&pc.local("Browser/User Data/Default/Cache/1"), b"cache");
    assert_eq!(look(&pc, &pc.local("Browser")).unwrap_err(), SkipReason::Protected);
}

#[test]
fn links_are_neither_followed_nor_taken() {
    let pc = Pc::new();
    write(&pc.documents("letter.txt"), b"mine");
    write(&pc.roaming("App/own.txt"), b"left");
    link_folder(&pc.documents(""), &pc.roaming("App/documents"));
    link_folder(&pc.documents(""), &pc.roaming("Linked"));
    assert_eq!(look(&pc, &pc.roaming("Linked")).unwrap_err(), SkipReason::Link);

    let left = look(&pc, &pc.roaming("App")).unwrap();
    assert_eq!(left.files(), 1);
    let control = Control::unattended();
    hold(&[&left], &[], &pc.guard, &pc.holding, &control, SystemTime::now()).unwrap();
    assert_eq!(fs::read(pc.documents("letter.txt")).unwrap(), b"mine");
    assert!(!pc.roaming("App/own.txt").exists());
}

#[test]
fn what_changed_since_stays() {
    let pc = Pc::new();
    write(&pc.roaming("App/a.txt"), b"a");
    write(&pc.roaming("App/b.txt"), b"b");
    let left = look(&pc, &pc.roaming("App")).unwrap();
    write(&pc.roaming("App/b.txt"), b"changed");
    write(&pc.roaming("App/new.txt"), b"new");
    let control = Control::unattended();
    let moved = hold(&[&left], &[], &pc.guard, &pc.holding, &control, SystemTime::now()).unwrap();
    assert_eq!(moved.files, 1);
    assert_eq!(moved.skipped[0].reason, SkipReason::Changed);
    assert!(pc.roaming("App/b.txt").exists() && pc.roaming("App/new.txt").exists());
}

#[test]
fn only_shortcuts_go_as_shortcuts() {
    let pc = Pc::new();
    let desktop = pc.locations.personal[0].clone();
    write(&desktop.join("Paint.lnk"), b"shortcut");
    write(&desktop.join("letter.docx"), b"mine");
    assert_eq!(
        LeftShortcut::look(&desktop.join("letter.docx")).unwrap_err(),
        SkipReason::NotAllowed
    );
    let left = LeftShortcut::look(&desktop.join("Paint.lnk")).unwrap();
    let control = Control::unattended();
    let moved = hold(&[], &[&left], &pc.guard, &pc.holding, &control, SystemTime::now()).unwrap();
    assert_eq!(moved.files, 1);
    assert!(!desktop.join("Paint.lnk").exists());
}

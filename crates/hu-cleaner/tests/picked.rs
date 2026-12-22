//! Large files and duplicates: the user's own files.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use common::{Pc, write};
use hu_cleaner::duplicates::{self, Options, RemoveError};
use hu_cleaner::holding::IfTaken;
use hu_cleaner::map::{self, Detail};
use hu_cleaner::{Control, SkipReason, large, picked};
use proptest::prelude::*;

const ANY_SIZE: Options = Options { min_bytes: 1 };

fn find(pc: &Pc) -> duplicates::Duplicates {
    duplicates::find(
        std::slice::from_ref(&pc.root),
        &pc.locations.personal,
        &ANY_SIZE,
        &pc.guard,
        &Control::unattended(),
    )
}

fn remove(
    pc: &Pc,
    set: &duplicates::Set,
    chosen: &[usize],
) -> Result<hu_cleaner::holding::Moved, RemoveError> {
    duplicates::remove(
        &[(set, &chosen.iter().copied().collect())],
        &pc.guard,
        &pc.holding,
        &Control::unattended(),
        SystemTime::now(),
    )
}

#[test]
fn copies_are_found_by_content_not_by_name() {
    let pc = Pc::new();
    let long = vec![1u8; 200_000];
    let mut differs_at_the_end = long.clone();
    *differs_at_the_end.last_mut().unwrap() = 2;
    write(&pc.root.join("stick/IMG_1.jpg"), &long);
    write(&pc.documents("holiday.jpg"), &long);
    write(&pc.documents("other.jpg"), &differs_at_the_end);
    write(&pc.root.join("Program Files/App/copy.jpg"), &long);
    write(&pc.documents("project/node_modules/copy.jpg"), &long);

    let found = find(&pc);
    assert_eq!(found.sets.len(), 1);
    let set = &found.sets[0];
    assert_eq!(set.bytes_spare(), 200_000);
    assert_eq!(set.copies.len(), 2);
    // The one in Documents looks like the original, though it's newer.
    assert!(set.copies[0].path.ends_with("holiday.jpg"));
    assert!(set.copies[0].likely_original);
    assert!(!set.copies[1].likely_original);
}

#[test]
fn two_names_for_one_file_are_not_copies() {
    let pc = Pc::new();
    write(&pc.documents("a.bin"), b"same file");
    fs::hard_link(pc.documents("a.bin"), pc.documents("b.bin")).unwrap();
    assert!(find(&pc).sets.is_empty());
}

#[test]
fn removing_every_copy_is_refused() {
    let pc = Pc::new();
    write(&pc.documents("a.bin"), b"twin");
    write(&pc.documents("b.bin"), b"twin");
    let found = find(&pc);
    let before = pc.snapshot();
    let refused = remove(&pc, &found.sets[0], &[0, 1]);
    assert!(matches!(refused, Err(RemoveError::NothingLeft)));
    assert_eq!(pc.snapshot(), before);
}

#[test]
fn nothing_goes_if_the_copy_that_stays_has_changed() {
    let pc = Pc::new();
    write(&pc.documents("a.bin"), b"twin");
    write(&pc.documents("b.bin"), b"twin");
    let set = find(&pc).sets.remove(0);
    fs::write(&set.copies[0].path, b"gone").unwrap();
    let before = pc.snapshot();
    let refused = remove(&pc, &set, &[1]).unwrap();
    assert_eq!((refused.files, refused.batch), (0, None));
    assert_eq!(refused.skipped[0].reason, SkipReason::LastCopy);
    assert_eq!(pc.snapshot(), before);
}

#[test]
fn naming_a_set_twice_cannot_remove_every_copy() {
    let pc = Pc::new();
    write(&pc.documents("a.bin"), b"twin");
    write(&pc.documents("b.bin"), b"twin");
    let set = find(&pc).sets.remove(0);
    let (first, second) = (BTreeSet::from([0]), BTreeSet::from([1]));
    let control = Control::unattended();
    let choices = [(&set, &first), (&set, &second)];
    let now = SystemTime::now();
    let moved = duplicates::remove(&choices, &pc.guard, &pc.holding, &control, now).unwrap();
    assert_eq!(moved.files, 1);
    assert_eq!(moved.skipped[0].reason, SkipReason::LastCopy);
}

#[test]
fn a_removed_copy_can_come_back() {
    let pc = Pc::new();
    write(&pc.documents("a.bin"), b"twin");
    write(&pc.documents("b.bin"), b"twin");
    let before = pc.snapshot();
    let set = find(&pc).sets.remove(0);
    let moved = remove(&pc, &set, &[1]).unwrap();
    assert_eq!(moved.files, 1);
    assert_eq!(pc.snapshot().len(), before.len() - 1);
    pc.holding.restore(moved.batch.unwrap(), None, IfTaken::Skip).unwrap();
    assert_eq!(pc.snapshot(), before);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever the user ticks, each content that was there before is still
    /// there afterwards.
    #[test]
    fn no_content_is_ever_lost(
        files in prop::collection::vec((0u8..4, 0u8..3), 2..20),
        ticked in prop::collection::vec(any::<bool>(), 20),
    ) {
        let pc = Pc::new();
        for (index, (content, folder)) in files.iter().enumerate() {
            write(&pc.documents(&format!("{folder}/{index}.bin")), &[*content; 100]);
        }
        let contents = |pc: &Pc| -> BTreeSet<Vec<u8>> {
            pc.snapshot().into_values().flatten().collect()
        };
        let before = contents(&pc);
        for set in find(&pc).sets {
            let chosen: Vec<usize> =
                (0..set.copies.len()).filter(|index| ticked[*index]).collect();
            let result = remove(&pc, &set, &chosen);
            prop_assert_eq!(result.is_err(), chosen.len() == set.copies.len());
        }
        prop_assert_eq!(contents(&pc), before);
    }
}

#[test]
fn large_files_are_listed_biggest_first() {
    let pc = Pc::new();
    for (name, size) in [("small", 10), ("huge", 9000), ("big", 500), ("tiny", 1)] {
        write(&pc.documents(name), &vec![0; size]);
    }
    write(&pc.windows("System32/driver.sys"), &[0; 7000]);
    let control = Control::unattended();
    let found = large::find(&[pc.root.clone(), pc.documents("")], 3, &pc.guard, &control);
    let seen: Vec<(&str, u64, bool)> = found
        .files
        .iter()
        .map(|file| {
            let name = file.path.file_name().unwrap().to_str().unwrap();
            (name, file.bytes, file.can_be_picked)
        })
        .collect();
    assert_eq!(seen, [("huge", 9000, true), ("driver.sys", 7000, false), ("big", 500, true)]);

    let moved =
        picked::hold_large_files(&found.files, &pc.guard, &pc.holding, &control, SystemTime::now())
            .unwrap();
    assert_eq!(moved.files, 2);
    assert_eq!(moved.skipped[0].reason, SkipReason::Protected);
    assert!(pc.windows("System32/driver.sys").exists());
}

#[test]
fn a_picked_path_has_to_be_plain() {
    let pc = Pc::new();
    write(&pc.windows("System32/a.dll"), b"system");
    for path in [
        pc.documents("../../../Windows/System32/a.dll"),
        Path::new("a.dll").to_owned(),
        pc.documents(""),
    ] {
        assert!(pc.guard.check_picked(&path).is_err(), "{}", path.display());
    }
}

#[test]
fn system_and_app_folders_are_refused() {
    let pc = Pc::new();
    for path in [
        pc.windows("explorer.exe"),
        pc.windows("System32/a.dll"),
        pc.local("App/state.db"),
        pc.roaming("App/settings.json"),
        pc.root.join("ProgramData/App/data"),
        pc.root.join("Program Files/App/app.exe"),
        pc.holding.folder().join("0"),
    ] {
        write(&path, b"needed");
        let refused = pc.guard.check_picked(&path).unwrap_err();
        assert_eq!(refused, SkipReason::Protected, "{}", path.display());
    }
    write(&pc.root.join("Games/video.mkv"), b"mine");
    assert!(pc.guard.check_picked(&pc.root.join("Games/video.mkv")).is_ok());
}

#[test]
fn encrypted_drives_and_backups_stay_whole() {
    let pc = Pc::new();
    let stick = pc.root.join("stick");
    let piece = vec![7u8; 50_000];
    for name in ["Huter Drive/files/1", "Huter Backup/files/1", "movie.mkv"] {
        write(&stick.join(name), &piece);
    }
    for folder in ["Huter Drive", "Huter Backup"] {
        write(&stick.join(folder).join("header.huter"), b"header");
    }

    let found = large::find(&[stick], 10, &pc.guard, &Control::unattended());
    let pickable: Vec<_> = found.files.iter().filter(|file| file.can_be_picked).collect();
    assert_eq!(found.files.len(), 5);
    assert_eq!(pickable.len(), 1);
    assert!(pickable[0].path.ends_with("movie.mkv"));
    assert!(find(&pc).sets.is_empty());
}

#[test]
fn the_map_adds_up() {
    let pc = Pc::new();
    write(&pc.documents("a/1"), &[1; 20_000]);
    write(&pc.documents("a/deep/deeper/2"), &[1; 40_000]);
    write(&pc.documents("b/3"), &[1; 10_000]);
    let detail = Detail { depth: 1, folders: 1 };
    let map = map::measure(&pc.documents(""), detail, &Control::unattended());
    assert_eq!(map.files, 3);
    assert!(map.bytes >= 70_000);
    assert_eq!(map.folders.len(), 1);
    assert_eq!(map.folders[0].name, "a");
    assert_eq!(map.folders[0].files, 2);
    assert!(map.folders[0].folders.is_empty());
}

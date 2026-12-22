//! Preview, clean and restore on a pretend PC.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use common::{DAY, Pc, in_40_days, link_folder, write};
use hu_cleaner::holding::{IfTaken, KEEP_FOR};
use hu_cleaner::junk::{self, Choice, Cleaned, Preview};
use hu_cleaner::{Control, SkipReason};

fn preview(pc: &Pc) -> Preview {
    junk::preview(pc.rules(), &pc.guard, &Control::unattended(), in_40_days())
}

fn clean(pc: &Pc, preview: &Preview, chosen: &BTreeSet<u32>) -> Cleaned {
    let control = Control::unattended();
    junk::apply(preview, chosen, &pc.guard, &pc.holding, &control, in_40_days()).unwrap()
}

fn group<'a>(preview: &'a Preview, key: &str) -> Option<&'a junk::Group> {
    preview.groups().iter().find(|group| group.key == key)
}

#[test]
fn a_preview_changes_nothing() {
    let pc = Pc::new();
    write(&pc.local("Temp/a/b.tmp"), b"junk");
    write(&pc.windows("MEMORY.DMP"), b"dump");
    let before = pc.snapshot();
    let preview = preview(&pc);
    assert_eq!(preview.items().len(), 2);
    assert_eq!(pc.snapshot(), before);
    assert!(pc.holding.batches().unwrap().is_empty());
}

#[test]
fn cleaning_and_restoring_gives_back_every_byte() {
    let pc = Pc::new();
    write(&pc.local("Temp/setup/deep/one.tmp"), b"one");
    write(&pc.local("Temp/two.tmp"), &[7; 5000]);
    write(&pc.local("CrashDumps/app.exe.123.dmp"), b"dump");
    write(&pc.documents("thesis.txt"), b"years of work");
    let before = pc.snapshot();

    let preview = preview(&pc);
    assert_eq!(group(&preview, "user-temp").unwrap().bytes, 5003);
    let cleaned = clean(&pc, &preview, &preview.recommended());
    assert_eq!(cleaned.moved.files, 3);
    assert_eq!(cleaned.moved.bytes, 5007);
    assert_eq!(cleaned.moved.skipped, []);
    assert_eq!(cleaned.empty_folders_removed, 2);
    assert!(!pc.local("Temp/setup").exists());
    assert!(pc.local("Temp").exists());
    assert_eq!(fs::read(pc.documents("thesis.txt")).unwrap(), b"years of work");

    let batch = cleaned.moved.batch.unwrap();
    let restored = pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    assert_eq!(restored.files, 3);
    assert_eq!(restored.skipped, []);
    assert_eq!(pc.snapshot(), before);
    assert!(pc.holding.batches().unwrap().is_empty());
}

#[test]
fn only_ticked_items_move() {
    let pc = Pc::new();
    for name in ["a", "b", "c"] {
        write(&pc.local(&format!("Temp/{name}.tmp")), name.as_bytes());
    }
    let preview = preview(&pc);
    let b = preview
        .page("user-temp", 0, 10)
        .into_iter()
        .find(|line| line.paths[0].ends_with("b.tmp"))
        .unwrap();
    clean(&pc, &preview, &BTreeSet::from([b.id, 9999]));
    assert!(pc.local("Temp/a.tmp").exists());
    assert!(!pc.local("Temp/b.tmp").exists());
    assert!(pc.local("Temp/c.tmp").exists());
}

#[test]
fn ticks_name_items_only_within_their_own_group() {
    let pc = Pc::new();
    for name in ["Temp/a.tmp", "Temp/b.tmp", "CrashDumps/app.dmp"] {
        write(&pc.local(name), b"junk");
    }
    let preview = preview(&pc);
    let ids = |group: &str| preview.whole_group(group);
    let (temp, dumps) = (ids("user-temp"), ids("app-crash-dumps"));
    let first = *temp.first().unwrap();
    let choice = |group: &str, ticked, differing: &[u32]| Choice {
        group: group.to_owned(),
        ticked,
        differing: differing.iter().copied().collect(),
    };
    let rest: BTreeSet<u32> = temp.iter().copied().filter(|id| *id != first).collect();
    assert_eq!(preview.chosen(&[choice("user-temp", true, &[])]), temp);
    assert_eq!(preview.chosen(&[choice("user-temp", true, &[first])]), rest);
    assert_eq!(preview.chosen(&[choice("user-temp", false, &[first])]), BTreeSet::from([first]));
    // A group can't smuggle in another group's item, and made-up names do nothing.
    let foreign = *dumps.first().unwrap();
    assert!(preview.chosen(&[choice("user-temp", false, &[foreign, 999])]).is_empty());
    assert!(preview.chosen(&[choice("C:/Windows", true, &[])]).is_empty());
}

#[test]
fn new_files_are_left_alone() {
    let pc = Pc::new();
    write(&pc.local("Temp/installer.tmp"), b"in use tomorrow");
    let control = Control::unattended();
    let in_six_days = SystemTime::now() + 6 * DAY;
    let early = junk::preview(pc.rules(), &pc.guard, &control, in_six_days);
    assert!(early.items().is_empty());

    // An old date from an archive doesn't make a new file old.
    let old = filetime::FileTime::from_unix_time(1_000_000_000, 0);
    filetime::set_file_mtime(pc.local("Temp/installer.tmp"), old).unwrap();
    let still = junk::preview(pc.rules(), &pc.guard, &control, in_six_days);
    assert!(still.items().is_empty());
}

#[test]
fn a_file_that_changed_after_the_preview_stays() {
    let pc = Pc::new();
    write(&pc.local("Temp/log.tmp"), b"old");
    let preview = preview(&pc);
    write(&pc.local("Temp/log.tmp"), b"new and longer");
    let cleaned = clean(&pc, &preview, &preview.recommended());
    assert_eq!(cleaned.moved.files, 0);
    assert_eq!(cleaned.moved.batch, None);
    assert_eq!(cleaned.moved.skipped[0].reason, SkipReason::Changed);
    assert_eq!(fs::read(pc.local("Temp/log.tmp")).unwrap(), b"new and longer");
}

#[test]
fn links_are_never_followed() {
    let pc = Pc::new();
    write(&pc.documents("secret.txt"), b"mine");
    link_folder(&pc.documents(""), &pc.local("Temp/sneaky"));
    let preview = preview(&pc);
    assert!(preview.items().is_empty());
    assert_eq!(fs::read(pc.documents("secret.txt")).unwrap(), b"mine");
}

#[test]
fn a_folder_swapped_for_a_link_after_the_preview_is_refused() {
    let pc = Pc::new();
    write(&pc.local("Temp/app/cache.tmp"), b"junk");
    let preview = preview(&pc);
    fs::rename(pc.local("Temp/app"), pc.local("moved-away")).unwrap();
    write(&pc.documents("cache.tmp"), b"mine");
    link_folder(&pc.documents(""), &pc.local("Temp/app"));

    let cleaned = clean(&pc, &preview, &preview.recommended());
    assert_eq!(cleaned.moved.files, 0);
    assert_eq!(cleaned.moved.skipped[0].reason, SkipReason::Link);
    assert_eq!(fs::read(pc.documents("cache.tmp")).unwrap(), b"mine");
}

#[test]
fn a_rule_folder_that_is_a_link_is_blocked() {
    let pc = Pc::new();
    write(&pc.documents("letter.txt"), b"mine");
    fs::remove_dir(pc.local("Temp")).unwrap();
    link_folder(&pc.documents(""), &pc.local("Temp"));
    let preview = preview(&pc);
    assert!(preview.items().is_empty());
    assert_eq!(group(&preview, "user-temp").unwrap().blocked, Some(SkipReason::Link));
}

#[test]
fn stopping_keeps_what_moved_restorable() {
    let pc = Pc::new();
    for number in 0..50 {
        write(&pc.local(&format!("Temp/{number}.tmp")), b"x");
    }
    let before = pc.snapshot();
    let preview = preview(&pc);
    let stop = AtomicBool::new(false);
    let seen = AtomicU64::new(0);
    let on_progress = |progress: hu_cleaner::Progress| {
        seen.store(progress.files, Ordering::Relaxed);
        stop.store(progress.files >= 10, Ordering::Relaxed);
    };
    let control = Control::new(&stop, &on_progress);
    let cleaned = junk::apply(
        &preview,
        &preview.recommended(),
        &pc.guard,
        &pc.holding,
        &control,
        in_40_days(),
    )
    .unwrap();
    assert!(cleaned.moved.stopped);
    assert_eq!(cleaned.moved.files, 10);
    assert_eq!(seen.load(Ordering::Relaxed), 10);
    pc.holding.restore(cleaned.moved.batch.unwrap(), None, IfTaken::Skip).unwrap();
    assert_eq!(pc.snapshot(), before);
}

#[test]
fn restoring_never_replaces_a_newer_file() {
    let pc = Pc::new();
    write(&pc.local("Temp/notes.tmp"), b"old");
    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    write(&pc.local("Temp/notes.tmp"), b"new");

    let restored = pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    assert_eq!(restored.skipped[0].reason, SkipReason::NameTaken);
    assert_eq!(fs::read(pc.local("Temp/notes.tmp")).unwrap(), b"new");
    assert_eq!(pc.holding.files(batch).unwrap().len(), 1);

    pc.holding.restore(batch, None, IfTaken::KeepBoth).unwrap();
    assert_eq!(fs::read(pc.local("Temp/notes.tmp")).unwrap(), b"new");
    assert_eq!(fs::read(pc.local("Temp/notes (restored).tmp")).unwrap(), b"old");
    assert!(pc.holding.batches().unwrap().is_empty());
}

#[test]
fn restoring_through_a_new_link_is_refused() {
    let pc = Pc::new();
    write(&pc.local("Temp/app/cache.tmp"), b"junk");
    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    link_folder(&pc.documents(""), &pc.local("Temp/app"));
    let restored = pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    assert_eq!(restored.skipped[0].reason, SkipReason::Link);
    assert!(!pc.documents("cache.tmp").exists());
}

#[test]
fn the_holding_area_empties_itself_after_seven_days_and_not_before() {
    let pc = Pc::new();
    write(&pc.local("Temp/a.tmp"), b"12345");
    let preview = preview(&pc);
    clean(&pc, &preview, &preview.recommended());
    let cleaned_at = in_40_days();

    let early = cleaned_at + KEEP_FOR - Duration::from_secs(120);
    assert_eq!(pc.holding.purge_expired(early).unwrap(), 0);
    // The clock went backwards: that must not count as "old".
    assert_eq!(pc.holding.purge_expired(SystemTime::UNIX_EPOCH).unwrap(), 0);
    assert_eq!(pc.holding.batches().unwrap().len(), 1);

    let late = cleaned_at + KEEP_FOR;
    assert_eq!(pc.holding.purge_expired(late).unwrap(), 5);
    assert!(pc.holding.batches().unwrap().is_empty());
    assert_eq!(fs::read_dir(pc.holding.folder()).unwrap().count(), 0);
}

#[test]
fn space_can_be_freed_at_once_if_the_user_says_so() {
    let pc = Pc::new();
    write(&pc.local("Temp/a.tmp"), &[0; 4096]);
    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    assert_eq!(pc.holding.delete_forever(batch).unwrap(), 4096);
    assert!(pc.holding.files(batch).is_err());
}

#[test]
fn a_crash_between_the_manifest_and_the_moves_loses_nothing() {
    let pc = Pc::new();
    write(&pc.local("Temp/a.tmp"), b"a");
    write(&pc.local("Temp/b.tmp"), b"b");
    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    // As if the power had failed before the first file moved.
    let first = &pc.holding.files(batch).unwrap()[0];
    let held = pc.holding.folder().join(batch.to_string()).join("files/0");
    fs::rename(held, &first.path).unwrap();

    assert_eq!(pc.holding.batches().unwrap()[0].files, 1);
    let restored = pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    assert_eq!((restored.files, restored.skipped.len()), (1, 0));
    assert_eq!(fs::read(pc.local("Temp/a.tmp")).unwrap(), b"a");
    assert_eq!(fs::read(pc.local("Temp/b.tmp")).unwrap(), b"b");
}

#[test]
fn a_damaged_manifest_is_never_cleaned_up() {
    let pc = Pc::new();
    write(&pc.local("Temp/a.tmp"), b"a");
    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    let folder = pc.holding.folder().join(batch.to_string());
    fs::write(folder.join("manifest.jsonl"), b"{ not json").unwrap();
    pc.holding.purge_expired(SystemTime::now() + 400 * DAY).unwrap();
    assert_eq!(fs::read(folder.join("files/0")).unwrap(), b"a");
}

#[cfg(windows)]
#[test]
fn a_file_in_use_stays() {
    let pc = Pc::new();
    write(&pc.local("Temp/open.tmp"), b"busy");
    let preview = preview(&pc);
    let _open = fs::File::open(pc.local("Temp/open.tmp")).unwrap();
    let cleaned = clean(&pc, &preview, &preview.recommended());
    assert_eq!(cleaned.moved.files, 0);
    assert_eq!(cleaned.moved.skipped[0].reason, SkipReason::InUse);
}

#[cfg(windows)]
#[test]
fn read_only_files_and_long_paths_come_back() {
    let pc = Pc::new();
    let long = format!("Temp/{}/{}/read-only.tmp", "a".repeat(120), "b".repeat(120));
    let path = pc.local(&long);
    write(&path, b"x");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();

    let preview = preview(&pc);
    let batch = clean(&pc, &preview, &preview.recommended()).moved.batch.unwrap();
    assert!(!path.exists());
    pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    assert!(permissions.readonly());
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
}

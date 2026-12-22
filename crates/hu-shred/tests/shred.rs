//! Shredding harmless files in temporary folders.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    fs,
    path::{Path, PathBuf},
};

use hu_shred::{Preview, Progress, Report, ShredError, look, shred};
use tempfile::TempDir;

fn folder() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("old/letters")).unwrap();
    fs::write(dir.path().join("old/letters/a.txt"), "Dear Mr Winter").unwrap();
    fs::write(dir.path().join("old/b.bin"), vec![7; 600_000]).unwrap();
    fs::write(dir.path().join("old/empty"), "").unwrap();
    fs::write(dir.path().join("keep.txt"), "still here").unwrap();
    dir
}

fn preview(path: PathBuf) -> Preview {
    look(&[path]).unwrap()
}

fn all(preview: &Preview) -> Report {
    shred(preview, &mut |_| true)
}

#[test]
fn a_folder_goes_with_everything_in_it_and_nothing_else() {
    let dir = folder();
    let list = preview(dir.path().join("old"));
    assert_eq!((list.files.len(), list.bytes, list.skipped.len()), (3, 600_014, 0));
    // Looking changes nothing.
    assert_eq!(fs::read(dir.path().join("old/letters/a.txt")).unwrap(), b"Dear Mr Winter");

    let mut last = None;
    let report = shred(&list, &mut |p| {
        last = Some(p);
        true
    });
    assert_eq!((report.shredded, report.bytes), (3, 600_014));
    assert!(report.failed.is_empty() && !report.stopped);
    assert_eq!(last, Some(Progress { done: 600_014, total: 600_014 }));
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["keep.txt"]);
    assert_eq!(fs::read(dir.path().join("keep.txt")).unwrap(), b"still here");
}

#[test]
fn single_files_leave_their_folder_alone() {
    let dir = folder();
    let path = dir.path().join("old/letters/a.txt");
    // Picked twice, it counts once.
    let list = look(&[path.clone(), path.clone()]).unwrap();
    assert_eq!(list.files.len(), 1);
    assert_eq!(all(&list).shredded, 1);
    assert!(!path.exists() && dir.path().join("old/letters").is_dir());
}

#[test]
fn what_changed_after_the_preview_is_left_alone() {
    let dir = folder();
    let list = preview(dir.path().join("old"));
    fs::write(dir.path().join("old/letters/a.txt"), "Dear Mr Winter, one more thing").unwrap();
    fs::write(dir.path().join("old/new.txt"), "not on the list").unwrap();
    let report = all(&list);
    assert_eq!((report.shredded, report.failed.len()), (2, 1));
    assert!(report.failed[0].1.contains("changed"));
    let kept = fs::read(dir.path().join("old/letters/a.txt")).unwrap();
    assert_eq!(kept, b"Dear Mr Winter, one more thing");
    assert_eq!(fs::read(dir.path().join("old/new.txt")).unwrap(), b"not on the list");
}

#[test]
fn a_file_with_a_second_name_is_left_alone() {
    let dir = folder();
    fs::hard_link(dir.path().join("keep.txt"), dir.path().join("old/also")).unwrap();
    let list = preview(dir.path().join("old"));
    assert_eq!(list.skipped.len(), 1);
    all(&list);
    assert_eq!(fs::read(dir.path().join("keep.txt")).unwrap(), b"still here");
    assert_eq!(fs::read(dir.path().join("old/also")).unwrap(), b"still here");

    // Also if it gets one after the preview.
    let list = preview(dir.path().join("old/also"));
    assert!(list.files.is_empty());
    fs::remove_file(dir.path().join("old/also")).unwrap();
    let list = preview(dir.path().join("keep.txt"));
    fs::hard_link(dir.path().join("keep.txt"), dir.path().join("second")).unwrap();
    assert_eq!(all(&list).shredded, 0);
    assert_eq!(fs::read(dir.path().join("second")).unwrap(), b"still here");
}

#[cfg(unix)]
#[test]
fn links_are_not_followed_even_if_they_appear_later() {
    let dir = folder();
    let link = dir.path().join("old/link");
    std::os::unix::fs::symlink(dir.path().join("keep.txt"), &link).unwrap();
    let list = preview(dir.path().join("old"));
    assert_eq!((list.files.len(), list.skipped.len()), (3, 1));
    let target = dir.path().join("old/b.bin");
    fs::remove_file(&target).unwrap();
    std::os::unix::fs::symlink(dir.path().join("keep.txt"), &target).unwrap();
    all(&list);
    assert_eq!(fs::read(dir.path().join("keep.txt")).unwrap(), b"still here");
}

#[test]
fn write_protected_files_stay() {
    let dir = folder();
    let path = dir.path().join("old/letters/a.txt");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).unwrap();
    let list = preview(dir.path().join("old"));
    assert_eq!((list.files.len(), list.skipped.len()), (2, 1));
    all(&list);
    assert_eq!(fs::read(&path).unwrap(), b"Dear Mr Winter");
    // Windows can't delete the temporary folder otherwise.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
}

#[test]
fn an_encrypted_drive_in_the_folder_is_left_alone() {
    let dir = folder();
    let drive = dir.path().join("old/Huter Drive");
    fs::create_dir_all(drive.join("files/ab")).unwrap();
    fs::write(drive.join("header.huter"), "header").unwrap();
    fs::write(drive.join("files/ab/object"), "object").unwrap();
    let list = preview(dir.path().join("old"));
    assert_eq!((list.files.len(), list.skipped.len()), (3, 1));
    all(&list);
    assert_eq!(fs::read(drive.join("files/ab/object")).unwrap(), b"object");
    assert_eq!(fs::read(drive.join("header.huter")).unwrap(), b"header");
}

#[test]
fn stopping_keeps_the_rest_and_says_what_was_hit() {
    let dir = folder();
    let list = preview(dir.path().join("old"));
    // `b.bin` comes first, and takes three steps.
    let report = shred(&list, &mut |p| p.done < 300_000);
    assert!(report.stopped);
    assert_eq!(report.shredded, 0);
    assert!(report.failed[0].0.ends_with("b.bin"));
    assert!(report.failed[0].1.contains("partly overwritten"));
    assert_eq!(fs::read(dir.path().join("old/letters/a.txt")).unwrap(), b"Dear Mr Winter");

    let untouched = shred(&list, &mut |_| false);
    assert!(untouched.stopped && untouched.shredded == 0 && untouched.failed.is_empty());
}

#[test]
fn the_system_is_off_limits() {
    let system = if cfg!(windows) { r"C:\Windows\System32" } else { "/usr" };
    let result = look(&[Path::new(system).to_path_buf()]);
    assert!(matches!(result, Err(ShredError::Protected(_))));
}

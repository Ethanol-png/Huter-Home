//! The backup commands, called through Tauri's own permission check. Everything
//! happens in temporary folders.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

mod common;

use std::{fs, path::Path};

use common::{app, call, call_from};
use serde_json::{Value, json};

const PASSWORD: &str = "otter-lamp-gravel-sunday";

/// What a page passes for a `Channel`.
const PROGRESS: &str = "__CHANNEL__:7";

fn new_backup(place: &Path) -> Value {
    json!({ "new": {
        "folder": place,
        "name": "Study PC",
        "method": "password",
        "cipher": "aes-256-gcm",
        "password": PASSWORD,
    }})
}

/// Chooses folders the way the dialog would. A test can't click in one.
fn choose(data: &Path, folders: &[&Path]) {
    fs::write(data.join("backups.json"), json!({ "folders": folders }).to_string()).unwrap();
}

#[test]
fn a_backup_can_be_made_run_opened_again_and_looked_into() {
    let (app, data) = app();
    let place = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let documents = pc.path().join("Documents");
    fs::create_dir_all(documents.join("Letters")).unwrap();
    fs::write(documents.join("Letters/hello.txt"), "Hello").unwrap();
    fs::write(documents.join("list.txt"), "Milk").unwrap();
    choose(data.path(), &[&documents]);

    let made = call(&app, "backup_create", new_backup(place.path())).unwrap();
    assert_eq!(made["backup"]["versions"], json!([]));
    assert_eq!(made["setup_key"], Value::Null);
    assert!(place.path().join("Huter Backup").is_dir());

    let run = || call(&app, "backup_run", json!({ "progress": PROGRESS })).unwrap();
    let first = run();
    assert_eq!(first["version"]["files"], 2);
    assert_eq!(first["version"]["new_bytes"], 9);
    assert_eq!(first["tried"]["intact"], true);
    assert_eq!(run()["version"]["new_bytes"], 0);

    let overview = call(&app, "backup_overview", json!({})).unwrap();
    assert_eq!(overview["folders"], json!([documents]));
    assert_eq!(overview["last"]["name"], "Study PC");
    assert_eq!(overview["last"]["intact"], true);
    let places = overview["places"].as_array().unwrap();
    assert!(places.iter().any(|p| p["backup"]["name"] == "Study PC"), "{places:?}");

    call(&app, "backup_lock", json!({})).unwrap();
    assert_eq!(call(&app, "backup_current", json!({})).unwrap(), Value::Null);
    let shut = call(&app, "backup_run", json!({ "progress": PROGRESS })).unwrap_err();
    assert_eq!(shut["code"], "locked");

    let folder = place.path().join("Huter Backup");
    let wrong = json!({ "unlock": { "folder": folder, "password": "not it" }});
    assert_eq!(call(&app, "backup_unlock", wrong).unwrap_err()["code"], "wrong-secret");
    let right = json!({ "unlock": { "folder": folder, "recovery_code": made["recovery_code"] }});
    let open = call(&app, "backup_unlock", right).unwrap();
    let versions = open["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2);

    let made = &versions[0]["made"];
    let files = |folder: Value| {
        let rows = call(&app, "backup_files", json!({ "made": made, "folder": folder })).unwrap();
        let rows = rows.as_array().unwrap().clone();
        rows.iter().map(|r| r["path"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(files(Value::Null), ["Documents"]);
    assert_eq!(files("Documents".into()), ["Documents/Letters", "Documents/list.txt"]);

    let check = json!({ "made": made, "progress": PROGRESS });
    assert_eq!(call(&app, "backup_check", check).unwrap()["intact"], 2);

    // The overview's note follows the newest version that is left.
    call(&app, "backup_remove_version", json!({ "made": made })).unwrap();
    let overview = call(&app, "backup_overview", json!({})).unwrap();
    assert_eq!(overview["last"]["made"], versions[1]["made"]);
    call(&app, "backup_remove_version", json!({ "made": versions[1]["made"] })).unwrap();
    let overview = call(&app, "backup_overview", json!({})).unwrap();
    assert_eq!(overview["last"], Value::Null);
}

#[test]
fn folders_are_suggested_until_the_list_is_changed() {
    let (app, data) = app();
    let (a, b) = (data.path().join("a"), data.path().join("b"));
    choose(data.path(), &[&a, &b]);
    let left = call(&app, "backup_remove_folder", json!({ "folder": a })).unwrap();
    assert_eq!(left, json!([b]));
    let left = call(&app, "backup_remove_folder", json!({ "folder": b })).unwrap();
    assert_eq!(left, json!([]));
    // An empty list stays empty. The suggestion doesn't come back.
    assert_eq!(call(&app, "backup_overview", json!({})).unwrap()["folders"], json!([]));

    let place = tempfile::tempdir().unwrap();
    call(&app, "backup_create", new_backup(place.path())).unwrap();
    let none = call(&app, "backup_run", json!({ "progress": PROGRESS })).unwrap_err();
    assert_eq!(none["code"], "no-folders");
}

#[test]
fn a_drive_isnt_taken_for_a_backup() {
    let (app, _data) = app();
    let place = tempfile::tempdir().unwrap();
    call(&app, "drive_create", new_backup(place.path())).unwrap();
    call(&app, "drive_lock", json!({})).unwrap();
    let unlock = json!({ "unlock": { "folder": place.path(), "password": PASSWORD }});
    assert_eq!(call(&app, "backup_unlock", unlock).unwrap_err()["code"], "not-a-vault");
}

#[test]
fn another_window_may_not_touch_backups() {
    let (app, _data) = app();
    for command in ["backup_overview", "backup_unlock", "backup_restore", "backup_remove_version"] {
        let error = call_from(&app, "other", command, json!({})).unwrap_err();
        assert!(error.to_string().contains("not allowed"), "{command}: {error}");
    }
}

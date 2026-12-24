//! The drive screen's commands, called through Tauri's own permission check.
//! The drives are made in temporary folders.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

mod common;

use common::{app, call, call_from};
use serde_json::{Value, json};

const PASSWORD: &str = "otter-lamp-gravel-sunday";

fn new_drive(folder: &std::path::Path, method: &str) -> Value {
    json!({ "new": {
        "folder": folder,
        "name": "Stick",
        "method": method,
        "cipher": "aes-256-gcm",
        "password": PASSWORD,
    }})
}

#[test]
fn a_drive_can_be_made_locked_and_opened_again() {
    let (app, _data) = app();
    let stick = tempfile::tempdir().unwrap();
    std::fs::write(stick.path().join("already here.txt"), "still here").unwrap();

    let made = call(&app, "drive_create", new_drive(stick.path(), "password")).unwrap();
    assert_eq!(made["drive"]["info"]["name"], "Stick");
    assert_eq!(made["setup_key"], Value::Null);
    let recovery = made["recovery_code"].as_str().unwrap();
    assert!(stick.path().join("Huter Drive").is_dir());
    let old = std::fs::read_to_string(stick.path().join("already here.txt")).unwrap();
    assert_eq!(old, "still here");

    assert_eq!(call(&app, "drive_current", json!({})).unwrap()["info"]["name"], "Stick");
    call(&app, "drive_lock", json!({})).unwrap();
    assert_eq!(call(&app, "drive_current", json!({})).unwrap(), Value::Null);
    let shut = call(&app, "drive_check", json!({})).unwrap_err();
    assert_eq!(shut["code"], "locked");

    let unlock = |rest: Value| {
        let mut body = json!({ "folder": stick.path() });
        body.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
        call(&app, "drive_unlock", json!({ "unlock": body }))
    };
    let wrong = unlock(json!({ "password": "not the password" })).unwrap_err();
    assert_eq!(wrong["code"], "wrong-secret");
    assert_eq!(call(&app, "drive_current", json!({})).unwrap(), Value::Null);
    assert_eq!(unlock(json!({ "password": PASSWORD })).unwrap()["read_only"], false);
    // Opening it again while it is open must not trip over its own lock.
    unlock(json!({ "recovery_code": recovery })).unwrap();
}

#[test]
fn an_authenticator_drive_is_never_made_without_a_checked_code() {
    let (app, _data) = app();
    let stick = tempfile::tempdir().unwrap();
    let new = || new_drive(stick.path(), "password-authenticator");

    assert_eq!(call(&app, "drive_create", new()).unwrap_err()["code"], "no-setup");
    let setup = call(&app, "drive_setup_start", json!({ "name": "Stick" })).unwrap();
    assert!(setup["qr_svg"].as_str().unwrap().contains("<svg"));
    let wrong = call(&app, "drive_setup_confirm", json!({ "code": "12" })).unwrap_err();
    assert_eq!(wrong["code"], "code-shape");
    assert_eq!(call(&app, "drive_create", new()).unwrap_err()["code"], "no-setup");
    assert!(!stick.path().join("Huter Drive").exists());
}

#[test]
fn weak_passwords_are_refused_by_the_app_and_not_only_the_screen() {
    let (app, _data) = app();
    let stick = tempfile::tempdir().unwrap();
    let mut new = new_drive(stick.path(), "password");
    new["new"]["password"] = "password1".into();
    assert_eq!(call(&app, "drive_create", new).unwrap_err()["code"], "weak-password");
    assert!(!stick.path().join("Huter Drive").exists());
    let body = json!({ "passphrase": "password1", "folder": stick.path() });
    let weak = call(&app, "drive_make_key", body).unwrap_err();
    assert_eq!(weak["code"], "weak-password");
}

#[test]
fn another_window_may_not_touch_the_drive() {
    let (app, _data) = app();
    for command in ["drive_current", "drive_unlock", "drive_copy_out", "drive_new_recovery_code"] {
        let error = call_from(&app, "other", command, json!({})).unwrap_err();
        assert!(error.to_string().contains("not allowed"), "{command}: {error}");
    }
}

#[test]
fn the_travelling_app_is_only_offered_when_there_is_one() {
    // The app is added to the installer, and a test build has none.
    let (app, _data) = app();
    let stick = tempfile::tempdir().unwrap();
    let body = json!({ "folder": stick.path() });
    assert_eq!(call(&app, "drive_travel_app", body.clone()).unwrap(), Value::Null);
    assert_eq!(call(&app, "drive_put_travel_app", body).unwrap_err()["code"], "no-travel-app");
    assert_eq!(std::fs::read_dir(stick.path()).unwrap().count(), 0);
}

#[test]
fn a_drive_that_is_gone_is_locked_at_once() {
    let (app, _data) = app();
    let stick = tempfile::tempdir().unwrap();
    call(&app, "drive_create", new_drive(stick.path(), "password")).unwrap();
    // A folder on this PC, so there is nothing to move in from beside it.
    std::fs::write(stick.path().join("loose.txt"), "x").unwrap();
    assert_eq!(call(&app, "drive_loose", json!({})).unwrap(), json!([]));

    // Windows doesn't let go of a folder with an open file in it.
    if std::fs::rename(stick.path().join("Huter Drive"), stick.path().join("gone")).is_ok() {
        let gone = call(&app, "drive_check", json!({})).unwrap_err();
        assert_eq!(gone["code"], "locked");
        assert_eq!(call(&app, "drive_current", json!({})).unwrap(), Value::Null);
    }
}

//! The shredder's commands, called through Tauri's own permission check, on
//! harmless files in temporary folders.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

mod common;

use std::fs;

use common::{app, call, call_from};
use huter_desktop::modules::shred::Shredder;
use serde_json::{Value, json};
use tauri::Manager as _;

const PROGRESS: &str = "__CHANNEL__:7";

#[test]
fn only_the_list_that_was_shown_last_can_be_shredded_and_only_once() {
    let (app, _data) = app();
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    for name in ["first.txt", "second.txt"] {
        fs::write(path(name), "harmless").unwrap();
    }
    // The dialog can't be clicked in a test, so this makes the lists directly.
    let offer = |name: &str| {
        let list = hu_shred::look(&[path(name)]).unwrap();
        serde_json::to_value(app.state::<Shredder>().offer(list)).unwrap()
    };
    let run =
        |number: &Value| call(&app, "shred_run", json!({ "number": number, "progress": PROGRESS }));

    assert_eq!(run(&json!(0)).unwrap_err()["code"], "no-list");
    let old = offer("first.txt");
    let new = offer("second.txt");
    assert_eq!((new["files"].as_u64(), new["bytes"].as_u64()), (Some(1), Some(8)));
    assert_eq!(run(&old["number"]).unwrap_err()["code"], "no-list");
    assert!(path("first.txt").exists() && path("second.txt").exists());

    assert_eq!(run(&new["number"]).unwrap()["shredded"], 1);
    assert!(path("first.txt").exists() && !path("second.txt").exists());
    fs::write(path("second.txt"), "harmless").unwrap();
    assert_eq!(run(&new["number"]).unwrap_err()["code"], "no-list");
    assert!(path("second.txt").exists());
}

#[test]
fn another_window_may_not_shred() {
    let (app, _data) = app();
    let error = call_from(&app, "other", "shred_run", json!({})).unwrap_err();
    assert!(error.to_string().contains("not allowed"), "{error}");
}

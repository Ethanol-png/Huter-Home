//! The drive screen's commands, called through Tauri's own permission check.
//! The drives are made in temporary folders.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use serde_json::{Value, json};
use tauri::{
    App, Manager as _, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

const PASSWORD: &str = "otter-lamp-gravel-sunday";

fn app() -> App<MockRuntime> {
    huter_desktop::configure(mock_builder())
        .build(tauri::generate_context!())
        .expect("the app builds")
}

fn call_from(
    app: &App<MockRuntime>,
    window: &str,
    command: &str,
    body: Value,
) -> Result<Value, Value> {
    let window = app.get_webview_window(window).unwrap_or_else(|| {
        WebviewWindowBuilder::new(app, window, Default::default()).build().unwrap()
    });
    let url = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap(),
        body: InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(&window, request).map(|body| body.deserialize().unwrap())
}

fn call(app: &App<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    call_from(app, "main", command, body)
}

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
    let app = app();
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
    let app = app();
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
    let app = app();
    let stick = tempfile::tempdir().unwrap();
    let mut new = new_drive(stick.path(), "password");
    new["new"]["password"] = "password1".into();
    assert_eq!(call(&app, "drive_create", new).unwrap_err()["code"], "weak-password");
    assert!(!stick.path().join("Huter Drive").exists());
    let weak = call(&app, "drive_make_key", json!({ "passphrase": "password1" })).unwrap_err();
    assert_eq!(weak["code"], "weak-password");
}

#[test]
fn another_window_may_not_touch_the_drive() {
    let app = app();
    for command in ["drive_current", "drive_unlock", "drive_copy_out", "drive_new_recovery_code"] {
        let error = call_from(&app, "other", command, json!({})).unwrap_err();
        assert!(error.to_string().contains("not allowed"), "{command}: {error}");
    }
}

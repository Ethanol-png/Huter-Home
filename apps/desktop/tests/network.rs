//! The network screen's commands, called through Tauri's own permission check.
//! Only those that answer without looking at the real network or changing it.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use serde_json::{Value, json};
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

fn call(command: &str, body: Value) -> Result<Value, Value> {
    let app = huter_desktop::configure(mock_builder()).build(tauri::generate_context!()).unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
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

#[test]
fn nobody_outside_is_asked_without_a_yes() {
    let answer = call("network_internet", json!({ "agreed": false }));
    assert_eq!(answer, Err(json!("This needs your yes first.")));
}

#[test]
fn every_country_can_be_picked() {
    let countries = call("network_countries", json!({})).unwrap();
    let countries = countries.as_array().unwrap();
    assert!(countries.len() > 200);
    assert!(countries.contains(&json!("DE")) && !countries.contains(&json!("ZZ")));
}

/// Without the service nothing changes, and the screen gets a sentence.
#[test]
fn a_change_without_the_service_fails_in_plain_words() {
    let target = json!({ "kind": "app", "path": r"C:\Games\chess.exe" });
    let answer = call("network_block", json!({ "target": target }));
    let text = answer.unwrap_err();
    let text = text.as_str().unwrap();
    assert!(text.ends_with('.') && text.contains(". "), "{text}");
}

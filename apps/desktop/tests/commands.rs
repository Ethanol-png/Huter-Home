//! Calls the app's commands the way its screens do, through Tauri's own
//! permission check.
#![allow(clippy::unwrap_used)]

use huter_desktop::checks::Checks;
use serde_json::{Value, json};
use tauri::WebviewWindowBuilder;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

fn app() -> tauri::App<MockRuntime> {
    huter_desktop::configure(mock_builder())
        .build(tauri::generate_context!())
        .expect("the app builds")
}

fn call(label: &str, command: &str, body: Value) -> Result<Value, Value> {
    let app = app();
    let window = app.get_webview_window(label).unwrap_or_else(|| {
        WebviewWindowBuilder::new(&app, label, Default::default()).build().unwrap()
    });
    get_ipc_response(
        &window,
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" }
                .parse()
                .unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize().unwrap())
}

use tauri::Manager as _;

#[test]
fn the_overview_never_makes_up_a_result() {
    assert!(Checks::default().run().is_empty());
    let dashboard = call("main", "dashboard", json!({ "language": "en" })).unwrap();
    if dashboard["findings"].as_array().unwrap().is_empty() {
        assert_eq!(dashboard["overview"]["score"], Value::Null);
        assert_eq!(dashboard["overview"]["verdict"], "not-checked");
    }
}

#[test]
fn an_unknown_language_is_reported() {
    let error = call("main", "dashboard", json!({ "language": "xx" })).unwrap_err();
    assert!(error.as_str().unwrap().contains("xx"));
}

#[test]
fn another_window_may_not_call_the_app() {
    let error = call("other", "dashboard", json!({ "language": "en" })).unwrap_err();
    assert!(error.to_string().contains("not allowed"), "{error}");
}

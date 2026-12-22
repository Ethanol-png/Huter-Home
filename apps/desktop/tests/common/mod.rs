//! Calls commands the way the screens do, through Tauri's own permission check.

use serde_json::Value;
use tauri::{
    App, Manager as _, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};
use tempfile::TempDir;

pub const PASSWORD: &str = "otter-lamp-gravel-sunday";

/// The app, with its settings in a temporary folder that must outlive it.
pub fn app() -> (App<MockRuntime>, TempDir) {
    let data = tempfile::tempdir().unwrap();
    let record = data.path().join("backups.json");
    let app = huter_desktop::configure_with(mock_builder(), Some(record))
        .build(tauri::generate_context!())
        .expect("the app builds");
    (app, data)
}

/// Calls a command from a window with this name.
pub fn call_from(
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

/// Calls a command from the main window.
pub fn call(app: &App<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    call_from(app, "main", command, body)
}

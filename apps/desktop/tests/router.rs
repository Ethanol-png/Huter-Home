//! The router screen's commands, called through Tauri's own permission check.
//!
//! The last test needs a new router. `tests/router/lab.sh` starts a virtual one.
//! Then run this in its network, with the router packages in a folder:
//! `HUETER_LAB_ROUTER=192.168.1.1 HUETER_ROUTER_PACKAGES=folder \
//!  cargo test -p huter-desktop --test router -- --ignored`
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::path::Path;

use hu_core::Catalog;
use hu_router::claim::Pairing;
use huter_desktop::modules::router::{MemoryStore, Routers, Store as _};
use serde_json::{Value, json};
use tauri::{
    App, Manager as _, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

/// Remembers routers only until the test ends, whatever this PC knows.
fn app(known: Option<&Pairing>) -> App<MockRuntime> {
    let app = huter_desktop::configure(mock_builder())
        .build(tauri::generate_context!())
        .expect("the app builds");
    let store = MemoryStore::default();
    if let Some(pairing) = known {
        store.save(pairing).unwrap();
    }
    app.state::<Routers>().remember_in(store);
    app
}

/// Nothing listens on port 9 of this PC.
fn router_that_is_off() -> Pairing {
    let text = json!({
        "address": "127.0.0.1:9",
        "fingerprint": "00".repeat(32),
        "username": "pc-1",
        "secret": "not a real secret",
    });
    Pairing::from_secret_text(&text.to_string()).unwrap()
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

fn on_overview(app: &App<MockRuntime>) -> Option<Value> {
    let board = call(app, "dashboard", json!({ "language": "en" })).unwrap();
    let findings = board["findings"].as_array().unwrap();
    findings.iter().find(|f| f["id"] == "router.settings").cloned()
}

#[test]
fn without_a_router_there_is_nothing_to_change() {
    let app = app(None);
    assert_eq!(call(&app, "router_overview", json!({})).unwrap()["at"], "none");
    for (command, body) in [
        ("router_devices", json!({})),
        ("router_fix", json!({ "id": "upnp-on" })),
        ("router_go_back", json!({ "id": 1 })),
        ("router_vpn_add", json!({ "name": "Phone", "host": "", "everything": false })),
    ] {
        assert_eq!(call(&app, command, body).unwrap_err()["code"], "none", "{command}");
    }
    assert_eq!(on_overview(&app), None, "people without a router don't hear about it");
}

#[test]
fn a_router_that_is_off_is_unknown_and_can_be_forgotten() {
    let app = app(Some(&router_that_is_off()));
    let seen = call(&app, "router_overview", json!({})).unwrap();
    assert_eq!(seen["at"], "away");
    assert_eq!(seen["why"]["code"], "away");
    assert!(!seen.to_string().contains("secret"), "{seen}");
    assert_eq!(on_overview(&app).unwrap()["status"], "unknown");

    assert_eq!(call(&app, "router_forget", json!({})).unwrap()["at"], "none");
    assert_eq!(on_overview(&app), None);
}

#[test]
fn passwords_only_go_to_addresses_at_home() {
    let app = app(None);
    for address in ["8.8.8.8", "example.com", ""] {
        let error = call(&app, "router_look", json!({ "address": address })).unwrap_err();
        assert_eq!(error["code"], "address", "{address}");
    }
    let nobody = call(&app, "router_look", json!({ "address": "127.0.0.1:9" })).unwrap();
    assert_eq!(nobody["is"], "nobody");
}

#[test]
fn an_update_needs_a_checked_download_first() {
    let app = app(Some(&router_that_is_off()));
    let body = json!({ "label": "", "progress": "__CHANNEL__:1" });
    let error = call(&app, "router_firmware_install", body).unwrap_err();
    assert_eq!(error["code"], "firmware");
    assert_eq!(call(&app, "router_first_save", json!({})).unwrap(), false);
}

#[test]
fn another_window_may_not_touch_the_router() {
    let app = app(None);
    for command in ["router_overview", "router_apply", "router_firmware_install", "router_forget"] {
        let error = call_from(&app, "other", command, json!({})).unwrap_err();
        assert!(error.to_string().contains("not allowed"), "{command}: {error}");
    }
}

/// The names that the router's scripts use, taken from their source.
fn between(text: &str, start: &str, end: char) -> Vec<String> {
    let parts = text.split(start).skip(1);
    parts.filter_map(|part| Some(part.split_once(end)?.0.to_owned())).collect()
}

#[test]
fn everything_the_router_says_has_words() {
    let catalog = Catalog::load("en").unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let agent = root.join("router/feed/hueter-agent/files/usr/share/ucode/hueter");
    let audit = std::fs::read_to_string(agent.join("audit.uc")).unwrap();
    let spots = between(&audit, "report('", '\'');
    assert!(spots.len() > 10, "{spots:?}");
    for id in spots {
        assert!(catalog.contains(&format!("router.{id}")), "{id}");
    }

    let cases = std::fs::read(root.join("router/bundle2uci/tests/invalid.json")).unwrap();
    let cases: Value = serde_json::from_slice(&cases).unwrap();
    let mut codes = Vec::new();
    for case in cases["cases"].as_array().unwrap() {
        for problem in case["expect"].as_array().unwrap() {
            codes.push(problem["code"].as_str().unwrap_or_default().to_owned());
        }
    }
    assert!(codes.len() > 20, "{codes:?}");
    for code in codes {
        assert!(catalog.contains(&format!("router.bundle.{code}")), "{code}");
    }
}

/// A new virtual router, from the first click to a change that is undone.
#[test]
#[ignore = "needs a new router that runs OpenWrt, see the top of this file"]
fn the_screen_works_with_a_router() {
    const PASSWORD: &str = "a password for the lab";
    let address = std::env::var("HUETER_LAB_ROUTER").unwrap();
    let app = app(None);

    let none = call(&app, "router_overview", json!({})).unwrap();
    assert_eq!(none["can_set_up"], true, "HUETER_ROUTER_PACKAGES has to name the packages");
    let seen = call(&app, "router_look", json!({ "address": address })).unwrap();
    assert_eq!(seen["is"], "fresh", "{seen}");

    let set_up = json!({
        "address": address,
        "fingerprint": seen["fingerprint"],
        "password": "",
        "newPassword": PASSWORD,
    });
    let here = call(&app, "router_set_up", set_up).unwrap();
    assert_eq!(here["at"], "here", "{here}");
    assert!(!here["findings"].as_array().unwrap().is_empty(), "a new router isn't perfect");
    let other = call(&app, "router_look", json!({ "address": address })).unwrap();
    assert_eq!(other["is"], "locked");

    let mut wishes = here["wishes"].clone();
    wishes["encrypted_dns"] = false.into();
    wishes["guest"]["on"] = true.into();
    let topics = call(&app, "router_plan", json!({ "wishes": wishes })).unwrap();
    assert!(topics.as_array().unwrap().contains(&json!("networks.guest")), "{topics}");
    let changed = call(&app, "router_apply", json!({ "wishes": wishes })).unwrap();
    assert_eq!(changed["wishes"]["guest"]["on"], true);
    let same = call(&app, "router_apply", json!({ "wishes": changed["wishes"] })).unwrap_err();
    assert_eq!(same["code"], "no-change");
    assert_eq!(on_overview(&app).unwrap()["module"], "router");

    let backup = &changed["backups"][0]["id"];
    let before = call(&app, "router_go_back", json!({ "id": backup })).unwrap();
    assert_eq!(before["wishes"]["guest"]["on"], false, "{before}");

    let devices = call(&app, "router_devices", json!({})).unwrap();
    let own = &devices.as_array().unwrap()[0];
    let change = json!({ "change": { "mac": own["mac"], "name": "Lab", "known": true } });
    let devices = call(&app, "router_device_change", change).unwrap();
    let named = devices.as_array().unwrap().iter().find(|d| d["name"] == "Lab").unwrap();
    assert_eq!(named["known"], true);

    if here["capabilities"]["wireguard"] == true {
        let add = json!({ "name": "Phone", "host": "home.example.net", "everything": false });
        let added = call(&app, "router_vpn_add", add).unwrap();
        assert!(added["qr_svg"].as_str().unwrap().contains("<svg"));
        let device = &added["router"]["vpn"]["devices"][0];
        assert_eq!(device["name"], "Phone");
        let gone = json!({ "address": device["address"] });
        let after = call(&app, "router_vpn_remove", gone).unwrap();
        assert_eq!(after["vpn"]["devices"], json!([]));
    }

    let wrong = json!({ "password": "not the password", "progress": "__CHANNEL__:1" });
    let error = call(&app, "router_firmware_prepare", wrong).unwrap_err();
    assert_eq!(error["code"], "password");
}

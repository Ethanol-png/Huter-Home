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

/// Every command of the Protect, Clean and Undo screens, with harmless input.
/// A misspelled argument or a missing permission shows up here on any system.
#[test]
fn the_pc_commands_can_be_called_and_change_nothing_by_themselves() {
    let progress = "__CHANNEL__:7";
    let look = [
        ("junk_find", json!({ "language": "en", "progress": progress })),
        ("places", json!({})),
        ("apps_installed", json!({})),
        ("pc_drives", json!({})),
        ("browser_extensions", json!({})),
        ("root_certificates", json!({})),
        ("pc_battery", json!({})),
        ("pc_crashes", json!({})),
        ("pc_about", json!({})),
        ("pc_serial_number", json!({})),
        ("pc_devices", json!({})),
        ("startup_items", json!({})),
        ("speed_results", json!({})),
        ("changes", json!({ "language": "en" })),
    ];
    for (command, body) in look {
        let answer = call("main", command, body);
        if cfg!(windows) {
            assert!(answer.is_ok(), "{command}: {answer:?}");
        } else {
            let message = answer.unwrap_err().to_string();
            assert!(message.contains("Windows"), "{command}: {message}");
        }
    }
    call("main", "job_stop", json!({})).unwrap();

    // Without a preview there is nothing that could be named, and made-up names
    // lead nowhere.
    let batch = "00000000deadbeef";
    let refused = [
        ("junk_files", json!({ "group": "user-temp", "from": 0 }), "first"),
        ("junk_clean", json!({ "choices": [], "progress": progress }), "first"),
        ("large_files_find", json!({ "place": "no such place", "progress": progress }), ""),
        ("large_files_remove", json!({ "chosen": [0], "progress": progress }), "first"),
        ("duplicates_find", json!({ "place": "../..", "progress": progress }), ""),
        (
            "duplicates_remove",
            json!({ "choices": [{ "set": 0, "copies": [0] }], "progress": progress }),
            "first",
        ),
        ("disk_map", json!({ "place": "/", "progress": progress }), ""),
        (
            "startup_switch",
            json!({ "source": "user-run", "name": "no such app", "enabled": false }),
            "",
        ),
        ("app_uninstall", json!({ "id": "user/no such app" }), ""),
        ("app_is_installed", json!({}), "first"),
        ("app_leftovers", json!({ "progress": progress }), "first"),
        ("app_leftovers_remove", json!({ "chosen": [0], "progress": progress }), "first"),
        ("change_undo", json!({ "id": "1", "language": "en" }), ""),
        ("held_files", json!({ "batch": batch }), ""),
        ("held_restore", json!({ "batch": batch, "keepBoth": false }), ""),
        ("held_delete", json!({ "batch": batch }), ""),
        ("held_delete", json!({ "batch": "../../Documents" }), "sixteen"),
        ("open_settings", json!({ "check": "https://example.com" }), "no settings page"),
    ];
    for (command, body, reason) in refused {
        let message = call("main", command, body).unwrap_err().to_string();
        assert!(message.contains(reason), "{command}: {message}");
        assert!(!message.contains("not allowed"), "{command} has no permission: {message}");
        assert!(!message.contains("missing required key"), "{command}: {message}");
    }
}

/// The Privacy screen's commands. Nothing here picks a file or opens a page.
#[test]
fn the_privacy_commands_check_what_they_are_given() {
    assert!(call("main", "app_permissions", json!({})).unwrap().is_array());
    let gone = json!({ "number": 9, "elsewhere": false, "progress": "__CHANNEL__:7" });
    assert_eq!(call("main", "photo_clean", gone).unwrap_err()["code"], "no-list");
    call("main", "photo_stop", json!({})).unwrap();
    let step = json!({ "guide": "breach", "step": "nothing" });
    assert_eq!(call("main", "guide_open", step).unwrap_err()["code"], "unknown");
    let tick = json!({ "guide": "nothing", "step": "change", "done": true });
    assert_eq!(call("main", "guide_tick", tick).unwrap_err()["code"], "unknown");
    assert!(call("other", "app_permissions", json!({})).is_err());
}

macro_rules! commands {
    ($($module:ident :: $name:ident),* $(,)?) => {
        const COMMANDS: &[&str] = &[$(stringify!($name)),*];
    };
}
include!("../src/commands.rs");

/// Every command has its permission in a capability that the app loads. A file in
/// `capabilities/` that `tauri.conf.json` doesn't name allows nothing.
#[test]
fn every_command_is_allowed() {
    let read = |path: &str| -> Value {
        let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let config = read("tauri.conf.json");
    let allowed: Vec<String> = config["app"]["security"]["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|name| {
            let capability = read(&format!("capabilities/{}.json", name.as_str().unwrap()));
            capability["permissions"].as_array().unwrap().clone()
        })
        .filter_map(|permission| permission.as_str().map(str::to_owned))
        .collect();
    for command in COMMANDS {
        let permission = format!("allow-{}", command.replace('_', "-"));
        assert!(allowed.contains(&permission), "{command} has no permission");
    }
}

/// The same through Tauri's own check, for the commands behind the fixes.
#[test]
fn the_fix_commands_can_be_called() {
    let change = json!({
        "action": "no.such.action",
        "params": null,
        "finding": "",
        "language": "en",
        "progress": "__CHANNEL__:7",
    });
    for (command, body) in [
        ("change_make", change),
        ("password_judge", json!({ "password": "correct horse", "language": "en" })),
        ("defender_overview", json!({ "language": "en" })),
        ("dns_overview", json!({ "language": "en" })),
    ] {
        if let Err(message) = call("main", command, body) {
            let message = message.to_string();
            assert!(!message.contains("not allowed"), "{command} has no permission: {message}");
            assert!(!message.contains("missing required key"), "{command}: {message}");
        }
    }
}

/// The report can be made anywhere, and nothing is saved before it was made.
#[test]
fn the_support_report_is_shown_before_it_can_be_saved() {
    let error = call("main", "support_report_save", json!({})).unwrap_err();
    assert!(error.as_str().unwrap().contains("first"), "{error}");
    let report = call("main", "support_report", json!({})).unwrap();
    assert!(report.as_str().unwrap().starts_with("Hüter Home support report"), "{report}");
    assert!(call("other", "support_report", json!({})).is_err());
}

/// The health report is shown before it can be saved, and a score that couldn't
/// be worked out is never a number.
#[test]
fn the_health_report_is_shown_before_it_can_be_saved() {
    let error = call("main", "health_report_save", json!({})).unwrap_err();
    assert!(error.as_str().unwrap().contains("first"), "{error}");
    let report = call("main", "health_report", json!({})).unwrap();
    assert_eq!(report["title"], "Hüter Home health report");
    assert!(report["warning"].as_str().unwrap().contains("may still appear"));
    if !cfg!(windows) {
        assert_eq!(report["sections"][0]["lines"][0]["detail"], "not checked");
    }
    for command in ["health_report", "health_report_save"] {
        assert!(call("other", command, json!({})).is_err(), "{command}");
    }
}

/// Only ids from the list are taken, before any dialog opens or file goes.
#[test]
fn the_own_data_commands_take_no_paths() {
    for command in ["own_data_export", "own_data_forget"] {
        for chosen in [json!(["C:\\Users"]), json!(["scan", "../undo"])] {
            let error = call("main", command, json!({ "chosen": chosen })).unwrap_err();
            assert!(error.as_str().unwrap().contains("no such kind"), "{command}: {error}");
        }
        assert!(call("other", command, json!({ "chosen": [] })).is_err());
    }
    match call("main", "own_data_list", json!({})) {
        Ok(list) => assert_eq!(list.as_array().unwrap().len(), 7),
        Err(error) => assert!(error.as_str().unwrap().contains("Windows"), "{error}"),
    }
}

/// A stick is named by its serial number, and looked up again on this PC.
#[test]
fn a_stick_is_only_scanned_if_it_is_plugged_in() {
    for about in ["stick:not-a-serial-number", r"C:\Users"] {
        let error = call("main", "scan_stick", json!({ "about": about })).unwrap_err();
        let message = error.to_string();
        assert!(!message.contains("not allowed"), "no permission: {message}");
        assert!(message.contains("drive"), "{message}");
    }
    assert!(call("other", "scan_stick", json!({ "about": "stick:1" })).is_err());
}

/// The sandbox gets only what was picked in the system's dialog, which isn't
/// opened here.
#[test]
fn the_screen_cannot_name_a_file_for_the_sandbox() {
    for body in [json!({}), json!({ "path": r"C:\Windows\System32\config\SAM" })] {
        let problem = call("main", "sandbox_open", body).unwrap_err();
        assert_eq!(problem["code"], "nothing-picked", "{problem}");
    }
    match call("main", "sandbox_state", json!({})) {
        Ok(state) => assert_eq!(state["picked"], Value::Null),
        Err(problem) => assert_eq!(problem["code"], "only-on-windows", "{problem}"),
    }
    for command in ["sandbox_state", "sandbox_pick", "sandbox_open"] {
        assert!(call("other", command, json!({})).is_err(), "{command}");
    }
}

/// It opens a page in the browser, so it isn't run here: only the refusal is.
#[test]
fn only_the_app_may_open_the_page_about_the_extension() {
    let error = call("other", "guard_open", json!({})).unwrap_err();
    assert!(error.to_string().contains("not allowed"), "{error}");
}

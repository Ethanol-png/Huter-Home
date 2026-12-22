//! The permission overview against made-up PCs.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

use hu_checkup::{Allowed, Permission, Switch, app_permissions, settings_page};
use hu_sysinfo::probe::fake::Fake;
use hu_sysinfo::{Hive, ReadError, Value};

use Hive::{CurrentUser as User, LocalMachine as Pc};

const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

fn key(rest: &str) -> String {
    format!(r"{STORE}\{rest}")
}

fn set(pc: Fake, rest: &str, value: &str) -> Fake {
    pc.set(User, &key(rest), "Value", value)
}

fn of(pc: &Fake, id: &str) -> Permission {
    app_permissions(pc).into_iter().find(|permission| permission.id == id).unwrap()
}

/// 2024-01-01 00:00:00 UTC, as Windows counts it.
const NEW_YEAR: i64 = 133_485_408_000_000_000;

#[test]
fn switches() {
    let on = set(Fake::default(), "webcam", "Allow");
    assert_eq!(of(&Fake::default(), "camera").switch, Switch::NotSet);
    assert_eq!(of(&on, "camera").switch, Switch::On);
    assert_eq!(of(&set(Fake::default(), "webcam", "Deny"), "camera").switch, Switch::Off);
    let for_pc = on.clone().set(Pc, &key("webcam"), "Value", "Deny");
    assert_eq!(of(&for_pc, "camera").switch, Switch::OffForPc);
    let policy = r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";
    let forced = for_pc.set(Pc, policy, "LetAppsAccessCamera", 2u32);
    assert_eq!(of(&forced, "camera").switch, Switch::OffByPolicy);
}

#[test]
fn one_unreadable_permission_leaves_the_others() {
    let pc =
        set(Fake::default(), "microphone", "Allow").deny(User, &key("webcam"), ReadError::Denied);
    assert_eq!(of(&pc, "camera").switch, Switch::Unknown);
    assert_eq!(of(&pc, "microphone").switch, Switch::On);
}

#[test]
fn store_apps_and_desktop_programs() {
    let mut pc = Fake::default();
    for (rest, value) in [
        ("webcam", "Allow"),
        (r"webcam\Microsoft.WindowsCamera_8wekyb", "Allow"),
        (r"webcam\Refused.App_123", "Deny"),
        (r"webcam\Asking.App_123", "Prompt"),
        (r"webcam\NonPackaged", "Allow"),
        (r"webcam\NonPackaged\C:#Apps#Zoom.exe", ""),
    ] {
        pc = set(pc, rest, value);
    }
    let zoom = key(r"webcam\NonPackaged\C:#Apps#Zoom.exe");
    let pc = pc.set(User, &zoom, "LastUsedTimeStart", Value::Number(NEW_YEAR)).set(
        User,
        &zoom,
        "LastUsedTimeStop",
        Value::Number(0),
    );

    let apps = of(&pc, "camera").apps;
    let names: Vec<_> = apps.iter().map(|app| (app.name.as_str(), app.allowed)).collect();
    // The fake lower-cases key names. Windows doesn't.
    assert_eq!(
        names,
        [
            ("zoom.exe", Allowed::Yes),
            ("asking.app", Allowed::Asks),
            ("microsoft.windowscamera", Allowed::Yes),
            ("refused.app", Allowed::No),
        ]
    );
    assert!(apps[0].desktop);
    assert_eq!(apps[0].id, r"c:\apps\zoom.exe");
    assert_eq!(apps[0].last_used.unwrap().unix_timestamp(), 1_704_067_200);
    assert_eq!(apps[2].last_used, None);
}

#[test]
fn every_permission_has_a_settings_page() {
    for permission in app_permissions(&Fake::default()) {
        let page = settings_page(&format!("permission.{}", permission.id));
        assert!(page.is_some_and(|page| page.starts_with("ms-settings:privacy-")));
    }
    assert_eq!(settings_page("permission.nothing"), None);
}

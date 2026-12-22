//! Every setting on the real Windows underneath: made unsafe, fixed, undone, and
//! put back to what it was.
//!
//! These tests change the PC they run on, so a plain `cargo test` leaves them
//! out. CI runs them on a throwaway machine:
//!
//! ```sh
//! cargo test -p hu-settings --test this_pc -- --ignored --test-threads=1
//! ```
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::sync::Arc;

use hu_fix::{Applied, Engine, Journal};
use hu_settings::{Data, Feature, Firewall, Hive, Place, Windows, actions, this_pc};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Puts a value back when the test ends, also if it fails.
struct PutBack(Arc<dyn Windows>, Vec<(Place, Option<Data>)>);

impl Drop for PutBack {
    fn drop(&mut self) {
        for (place, data) in &self.1 {
            self.0.set_value(*place, data.as_ref()).unwrap();
        }
    }
}

/// The machines that CI rents have this policy, so Hüter leaves the setting to
/// it. Without the policy the setting has to work too.
const TELEMETRY_POLICY: Place =
    pc(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry");

/// Sets the values, runs the fix, checks that they changed, undoes it, and checks
/// that they are what they were set to.
fn there_and_back(action: &str, setting: &str, unsafe_values: &[(Place, Data)]) {
    let pc = this_pc();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&pc), Journal::open(folder.path()).unwrap());
    let read = || unsafe_values.iter().map(|(place, _)| pc.value(*place).unwrap());
    let _put_back =
        PutBack(pc.clone(), unsafe_values.iter().map(|(place, _)| *place).zip(read()).collect());
    for (place, data) in unsafe_values {
        pc.set_value(*place, Some(data)).unwrap();
    }
    let params = json!({ "setting": setting });
    assert_eq!(engine.is_done(action, &params), Ok(false), "{setting}");
    let Applied::Changed(record) = engine.apply(action, &params, "").unwrap() else {
        panic!("{setting} had nothing to do")
    };
    for ((place, before), after) in unsafe_values.iter().zip(read()) {
        assert_ne!(Some(before), after.as_ref(), "{place:?}");
    }
    engine.undo(&record.id, false).unwrap();
    for ((place, before), after) in unsafe_values.iter().zip(read()) {
        assert_eq!(Some(before), after.as_ref(), "{place:?}");
    }
    println!("{setting}: fixed and undone");
}

const fn pc(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::LocalMachine, key, name }
}
const fn mine(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::CurrentUser, key, name }
}

#[test]
#[ignore = "changes this PC"]
fn settings_of_the_pc() {
    const UAC: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
    const TERMINAL: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
    const RDP: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
    const UPDATE: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
    let zero = || Data::Number(0);
    let later = || Data::Text("2030-01-01T00:00:00Z".to_owned());
    let prompts = [
        (pc(UAC, "EnableLUA"), zero()),
        (pc(UAC, "ConsentPromptBehaviorAdmin"), zero()),
        (pc(UAC, "PromptOnSecureDesktop"), zero()),
    ];
    let change = |setting, values: &[_]| there_and_back("windows.safe-setting", setting, values);
    let explorer = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
    change("smart-screen", &[(pc(explorer, "SmartScreenEnabled"), Data::Text("Off".to_owned()))]);
    change("permission-prompts", &prompts);
    change("strong-prompts", &prompts[1..]);
    change("remote-desktop-off", &[(pc(TERMINAL, "fDenyTSConnections"), zero())]);
    change("remote-desktop-sign-in", &[(pc(RDP, "UserAuthentication"), zero())]);
    let config = r"SYSTEM\CurrentControlSet\Control\CI\Config";
    change("driver-blocklist", &[(pc(config, "VulnerableDriverBlocklistEnable"), zero())]);
    let data = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";
    let this = this_pc();
    let _put_back =
        PutBack(this.clone(), vec![(TELEMETRY_POLICY, this.value(TELEMETRY_POLICY).unwrap())]);
    this.set_value(TELEMETRY_POLICY, None).unwrap();
    change("less-diagnostic-data", &[(pc(data, "AllowTelemetry"), Data::Number(3))]);
    change(
        "resume-updates",
        &[
            (pc(UPDATE, "PauseUpdatesExpiryTime"), later()),
            (pc(UPDATE, "PauseQualityUpdatesEndTime"), later()),
        ],
    );
}

#[test]
#[ignore = "changes this PC"]
fn settings_of_the_user() {
    let change = |setting, place, data| {
        there_and_back("user.safe-setting", setting, &[(place, Data::Number(data))]);
    };
    let handlers = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
    let ads = r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
    let clipboard = r"Software\Microsoft\Clipboard";
    change("auto-play-off", mine(handlers, "DisableAutoplay"), 0);
    change("advertising-id-off", mine(ads, "Enabled"), 1);
    change("clipboard-sync-off", mine(clipboard, "EnableCloudClipboard"), 1);
}

#[test]
#[ignore = "changes this PC"]
fn the_firewall() {
    let pc = this_pc();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&pc), Journal::open(folder.path()).unwrap());
    let original = pc.firewall().unwrap();
    let half = Firewall { public: false, private: true, work: false };
    pc.set_firewall(half).unwrap();
    let applied = engine.apply("firewall.turn-on", &Value::Null, "").unwrap();
    let on = pc.firewall().unwrap();
    let Applied::Changed(record) = applied else { panic!("nothing to do") };
    engine.undo(&record.id, false).unwrap();
    let undone = pc.firewall().unwrap();
    pc.set_firewall(original).unwrap();
    assert_eq!(on, Firewall { public: true, private: true, work: true });
    assert_eq!(undone, half);
}

#[test]
#[ignore = "changes this PC"]
fn the_update_service() {
    let pc = this_pc();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&pc), Journal::open(folder.path()).unwrap());
    let original = pc.service_start("wuauserv").unwrap();
    pc.set_service_start("wuauserv", 4).unwrap();
    let applied = engine.apply("windows-update.turn-on", &Value::Null, "").unwrap();
    let on = pc.service_start("wuauserv").unwrap();
    let Applied::Changed(record) = applied else { panic!("nothing to do") };
    engine.undo(&record.id, false).unwrap();
    let undone = pc.service_start("wuauserv").unwrap();
    pc.set_service_start("wuauserv", original).unwrap();
    assert_eq!((on, undone), (3, 4));
}

/// Uses a small part that comes and goes without a restart. The old file sharing
/// itself is only looked at.
#[test]
#[ignore = "changes this PC"]
fn optional_parts_of_windows() {
    const PART: &str = "TelnetClient";
    let pc = this_pc();
    println!("old file sharing: {:?}", pc.feature("SMB1Protocol"));
    assert_eq!(pc.feature(PART), Ok(Feature::Off));
    let told = RefCell::new(Vec::new());
    pc.set_feature(PART, true, &|done| told.borrow_mut().push(done)).unwrap();
    assert_eq!(pc.feature(PART), Ok(Feature::On));
    pc.set_feature(PART, false, &|_| ()).unwrap();
    assert_eq!(pc.feature(PART), Ok(Feature::Off));
    assert_eq!(told.borrow().iter().flatten().last(), Some(&1.0));
    assert_eq!(pc.feature("NoSuchPart").map_err(|e| e.to_string().is_empty()), Err(false));
}

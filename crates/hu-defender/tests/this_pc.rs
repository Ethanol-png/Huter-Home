//! Defender's settings on the real Windows underneath: made weak, fixed, undone,
//! and put back. See `crates/hu-settings/tests/this_pc.rs` for how to run them.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use hu_defender::{Protection, Rule, actions, this_pc};
use hu_fix::{Applied, Engine, Journal};
use serde_json::json;
use tempfile::TempDir;

#[test]
#[ignore = "changes this PC"]
fn protections_and_rules() {
    let defender = this_pc();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&defender), Journal::open(folder.path()).unwrap());
    let before = defender.settings().unwrap();
    println!("{before:?}");
    assert!(before.in_use, "Defender is the antivirus of this machine");

    for (protection, original) in [
        (Protection::UnwantedApps, before.unwanted_apps),
        (Protection::NetworkProtection, before.network_protection),
        (Protection::RansomwareShield, before.ransomware_shield),
    ] {
        defender.set(protection, 0).unwrap();
        let weak = defender.settings().unwrap();
        let params = json!({ "protection": protection });
        let applied = engine.apply("defender.turn-on", &params, "").unwrap();
        let Applied::Changed(record) = applied else { panic!("{protection:?}: nothing to do") };
        assert_ne!(defender.settings().unwrap(), weak, "{protection:?}");
        engine.undo(&record.id, false).unwrap();
        assert_eq!(defender.settings().unwrap(), weak, "{protection:?}");
        defender.set(protection, original).unwrap();
        println!("{protection:?}: fixed and undone");
    }

    for &rule in Rule::ALL {
        let original = defender.settings().unwrap();
        let params = json!({ "rule": rule });
        if let Applied::Changed(record) = engine.apply("defender.rule", &params, "").unwrap() {
            assert_eq!(defender.settings().unwrap().rules[rule.id()], 1, "{rule:?}");
            engine.undo(&record.id, false).unwrap();
        }
        assert_eq!(defender.settings().unwrap(), original, "{rule:?}");
        println!("{rule:?}: switched on and back");
    }

    let params = json!({ "path": r"C:\Windows\System32\notepad.exe" });
    let applied = engine.apply("defender.allow-app", &params, "").unwrap();
    let Applied::Changed(record) = applied else { panic!("notepad is allowed already") };
    engine.undo(&record.id, false).unwrap();
    let after = defender.settings().unwrap();
    assert_eq!(after, before, "everything is as it was");
}

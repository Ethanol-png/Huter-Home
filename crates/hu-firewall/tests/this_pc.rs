//! The real firewall underneath. These tests change the PC they run on, so a
//! plain `cargo test` leaves them out. CI runs them on a throwaway machine:
//!
//! ```sh
//! cargo test -p hu-firewall --test this_pc -- --ignored --test-threads=1
//! ```
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use hu_firewall::{Kind, actions, own_rules, remove_own_rules, this_pc};
use hu_fix::{Applied, Engine, Journal};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Takes away what a failed test left behind.
struct CleanUp;

impl Drop for CleanUp {
    fn drop(&mut self) {
        remove_own_rules(&*this_pc()).unwrap();
    }
}

fn engine(folder: &TempDir) -> Engine {
    Engine::new(actions(&this_pc()), Journal::open(folder.path().join("journal")).unwrap())
}

fn change(engine: &Engine, name: &str, params: &Value) -> String {
    match engine.apply(name, params, "").unwrap() {
        Applied::Changed(record) => record.id,
        Applied::AlreadyDone => panic!("{name} had nothing to do"),
    }
}

fn powershell(script: &str) -> String {
    let output =
        Command::new("powershell").args(["-NoProfile", "-Command", script]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

/// Every rule that isn't Hüter's, with all that could change about it, as
/// Windows' own tools see it.
fn foreign_rules() -> String {
    let rules = powershell(
        "Get-NetFirewallRule -PolicyStore PersistentStore | Where-Object Group -ne 'Hueter Home' |
         Sort-Object Name | ForEach-Object { \"$($_.Name)|$($_.Enabled)|$($_.Action)|$($_.Direction)|$($_.Profile)\" }",
    );
    assert!(rules.lines().count() > 50, "{rules}");
    rules
}

/// A program of our own that can be blocked: a copy of curl.
fn copy_of_curl(folder: &TempDir) -> PathBuf {
    // Windows' own short names, such as RUNNER~1, are not accepted.
    let copy = std::fs::canonicalize(folder.path()).unwrap().join("chess.exe");
    let copy = PathBuf::from(copy.to_str().unwrap().trim_start_matches(r"\\?\"));
    std::fs::copy(r"C:\Windows\System32\curl.exe", &copy).unwrap();
    copy
}

fn reaches_the_internet(curl: &Path) -> bool {
    Command::new(curl)
        .args(["-s", "-o", "NUL", "--max-time", "15", "--retry", "2", "https://github.com"])
        .status()
        .unwrap()
        .success()
}

#[test]
#[ignore = "changes this PC"]
fn a_blocked_app_is_cut_off_until_it_is_undone() {
    let (folder, _clean_up) = (TempDir::new().unwrap(), CleanUp);
    let engine = engine(&folder);
    let curl = copy_of_curl(&folder);
    let before = foreign_rules();
    assert!(reaches_the_internet(&curl));

    let params = json!({"kind": "app", "path": curl});
    let id = change(&engine, "firewall.block", &params);
    assert!(!reaches_the_internet(&curl), "still gets through");
    assert!(reaches_the_internet(Path::new(r"C:\Windows\System32\curl.exe")));
    assert_eq!(engine.apply("firewall.block", &params, "").unwrap(), Applied::AlreadyDone);
    let own = own_rules(&this_pc().rules().unwrap());
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].label, "chess.exe");

    engine.undo(&id, false).unwrap();
    assert!(reaches_the_internet(&curl));
    assert!(this_pc().rules().unwrap().is_empty());
    assert_eq!(foreign_rules(), before);
}

#[test]
#[ignore = "changes this PC"]
fn a_rule_of_somebody_else_is_never_removed() {
    let name = "Hueter: chess.exe [block-app-0123456789abcdef/1]";
    powershell(&format!(
        "New-NetFirewallRule -DisplayName '{name}' -Direction Outbound -Action Block \
         -RemoteAddress 192.0.2.1 | Out-Null"
    ));
    let pc = this_pc();
    let result = pc.remove(name);
    let own = pc.rules().unwrap();
    let left = powershell(&format!(
        "$r = @(Get-NetFirewallRule -DisplayName '{}'); $r.Count; $r | Remove-NetFirewallRule",
        name.replace('[', "`[").replace(']', "`]")
    ));
    assert!(result.is_err());
    assert!(own.is_empty());
    assert_eq!(left.trim(), "1");
}

#[test]
#[ignore = "changes this PC"]
fn a_country_and_a_list_can_be_blocked() {
    let (folder, _clean_up) = (TempDir::new().unwrap(), CleanUp);
    let engine = engine(&folder);
    for params in [
        json!({"kind": "country", "country": "NL"}),
        json!({"kind": "addresses", "name": "My list", "addresses": ["192.0.2.1", "192.0.2.5-192.0.2.9", "2001:db8::1"]}),
    ] {
        let start = Instant::now();
        let id = change(&engine, "firewall.block", &params);
        println!("{} rules in {:?}", this_pc().rules().unwrap().len(), start.elapsed());
        let own = own_rules(&this_pc().rules().unwrap());
        let gone = change(&engine, "firewall.remove-rule", &json!({"key": own[0].key}));
        engine.undo(&gone, false).unwrap();
        engine.undo(&id, false).unwrap();
        assert!(this_pc().rules().unwrap().is_empty());
    }
}

#[test]
#[ignore = "changes this PC"]
fn travel_mode_and_lock_down_go_there_and_back() {
    let folder = TempDir::new().unwrap();
    let engine = engine(&folder);
    let pc = this_pc();
    let networks = pc.networks().unwrap();
    println!("{networks:?}");
    let network = networks.first().expect("the test machine is on a network").clone();
    // Start from a home network, whatever the machine came with.
    if network.kind == Kind::Public {
        pc.set_kind(&network.id, Kind::Private).unwrap();
    }
    let rules = foreign_rules();
    let before = (pc.refuses_all().unwrap(), pc.kind(&network.id).unwrap());

    let travel = change(&engine, "travel.turn-on", &json!({"networks": [network.id]}));
    assert!(pc.refuses_all().unwrap().public);
    let category = "(Get-NetConnectionProfile | Select-Object -First 1).NetworkCategory";
    assert_eq!(powershell(category).trim(), "Public");
    engine.undo(&travel, false).unwrap();
    assert_eq!((pc.refuses_all().unwrap(), pc.kind(&network.id).unwrap()), before);

    let locked = change(&engine, "firewall.lock-down", &Value::Null);
    let all = pc.refuses_all().unwrap();
    assert!(all.public && all.private && all.work);
    engine.undo(&locked, false).unwrap();
    assert_eq!((pc.refuses_all().unwrap(), pc.kind(&network.id).unwrap()), before);

    assert_eq!(foreign_rules(), rules);
    pc.set_kind(&network.id, network.kind).unwrap();
}

#[test]
#[ignore = "changes this PC"]
fn the_firewall_says_who_gets_in() {
    let (folder, _clean_up) = (TempDir::new().unwrap(), CleanUp);
    let engine = engine(&folder);
    let app = copy_of_curl(&folder);
    let pc = this_pc();
    println!("before: {:?}", pc.lets_in(&app, 8080).unwrap());
    change(&engine, "firewall.block", &json!({"kind": "app", "path": app}));
    assert_ne!(pc.lets_in(&app, 8080).unwrap(), Some(true));
}

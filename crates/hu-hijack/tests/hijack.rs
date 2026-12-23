#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use hu_core::{Check, Status};
use hu_hijack::HijackCheck;
use hu_sysinfo::probe::fake::Fake;
use hu_sysinfo::{Hive, ReadError};

const CHROME: &str = r"SOFTWARE\Policies\Google\Chrome";
const INTERNET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

fn hosts(content: &str) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("hosts");
    fs::write(&file, content).unwrap();
    (folder, file)
}

fn check(pc: Fake, content: &str) -> hu_core::Finding {
    let (_folder, file) = hosts(content);
    HijackCheck { probe: Arc::new(pc), hosts: Some(file) }.run()
}

#[test]
fn an_untouched_pc_is_fine() {
    let content = "# Windows' own comment\r\n127.0.0.1 localhost\r\n0.0.0.0 ads.example.com\r\n";
    let finding = check(Fake::default(), content);
    assert_eq!(finding.status, Status::Good);
    assert!(finding.evidence.is_empty());
}

#[test]
fn a_hijacked_browser_policy_is_found() {
    let pc = Fake::default()
        .set(Hive::LocalMachine, CHROME, "HomepageLocation", "http://search.example")
        .set(Hive::CurrentUser, CHROME, "HomepageLocation", "http://search.example")
        .set(
            Hive::LocalMachine,
            &format!(r"{CHROME}\ExtensionInstallForcelist"),
            "1",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;https://updates.example/crx",
        );
    let finding = check(pc, "");
    assert_eq!(finding.status, Status::Attention);
    let seen: Vec<&str> = finding.evidence.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(seen, ["Chrome has its home page set for it", "Chrome is made to add an extension"]);
}

#[test]
fn a_proxy_counts_only_while_it_is_on() {
    let proxy = |on: u32| {
        Fake::default().set(Hive::CurrentUser, INTERNET, "ProxyEnable", on).set(
            Hive::CurrentUser,
            INTERNET,
            "ProxyServer",
            "203.0.113.5:8080",
        )
    };
    assert_eq!(check(proxy(0), "").status, Status::Good);
    assert_eq!(check(proxy(1), "").status, Status::Attention);
}

#[test]
fn redirected_sites_and_blocked_updates_are_found() {
    let content = "203.0.113.9 www.google.com notgoogle.com # comment\n\
                   0.0.0.0 download.windowsupdate.com\n\
                   0.0.0.0 telemetry.microsoft.com\n";
    let finding = check(Fake::default(), content);
    let seen: Vec<&str> = finding.evidence.iter().map(|e| e.value.as_str()).collect();
    assert_eq!(seen, ["www.google.com → 203.0.113.9", "download.windowsupdate.com → 0.0.0.0"]);
}

#[test]
fn what_cannot_be_read_is_unknown_and_not_fine() {
    let pc = Fake::default().deny(Hive::LocalMachine, CHROME, ReadError::Denied);
    assert_eq!(check(pc, "").status, Status::Unknown);
    let missing = HijackCheck { probe: Arc::new(Fake::default()), hosts: None };
    assert_eq!(missing.run().status, Status::Unknown);
}

#[test]
fn text_from_the_pc_is_shortened() {
    let long = format!("http://{}\n", "a".repeat(500));
    let pc = Fake::default().set(Hive::LocalMachine, CHROME, "HomepageLocation", long.as_str());
    let finding = check(pc, "");
    assert_eq!(finding.evidence[0].value.chars().count(), 201);
}

//! Installs an old version of a small app with winget and lets Hüter update it.
//! See `crates/hu-settings/tests/this_pc.rs` for how to run it.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;

use hu_app_updates::{UpdateApp, WhichApp, this_pc};
use hu_fix::{Actions, Applied, Engine, Journal};
use serde_json::json;
use tempfile::TempDir;

/// One file, without an installer that could ask something.
const APP: &str = "jqlang.jq";
const OLD: &str = "1.7.1";

fn winget(arguments: &[&str]) {
    let status = Command::new("winget").args(arguments).status().unwrap();
    println!("winget {arguments:?}: {status}");
}

#[test]
#[ignore = "changes this PC"]
fn an_old_app_is_updated() {
    winget(&[
        "install",
        "--exact",
        "--id",
        APP,
        "--version",
        OLD,
        "--source",
        "winget",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
    ]);
    let updates = this_pc().updates().unwrap();
    for update in &updates {
        println!("{update:?}");
    }
    let update = updates.iter().find(|update| update.id == APP).unwrap();
    assert_eq!(update.installed, OLD);

    let folder = TempDir::new().unwrap();
    let action = UpdateApp::new(this_pc()).telling(|id, progress| println!("{id}: {progress:?}"));
    let journal = Journal::open(folder.path()).unwrap();
    let engine = Engine::new(Actions::new().with(action), journal);
    let applied = engine.apply("app.update", &json!(WhichApp::from(update)), "").unwrap();
    assert!(matches!(applied, Applied::Changed(_)));
    assert!(this_pc().updates().unwrap().iter().all(|update| update.id != APP));
    winget(&["uninstall", "--exact", "--id", APP, "--silent", "--disable-interactivity"]);
}

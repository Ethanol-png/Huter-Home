//! What the app knows about its checks and cleaning rules fits together.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;

use hu_cleaner::{Locations, rules};
use hu_core::{Catalog, Status};
use huter_desktop::checks::Checks;
use huter_desktop::folders;

#[test]
fn the_folder_belongs_to_the_app() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    assert_eq!(config["identifier"], folders::IDENTIFIER);
}

#[test]
fn every_check_has_its_own_name_and_words() {
    let catalog = Catalog::load("en").unwrap();
    let findings = Checks::all().run();
    let ids: BTreeSet<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
    assert_eq!(ids.len(), findings.len(), "two checks share a name");
    for finding in &findings {
        assert!(catalog.contains(&finding.text.id), "{} has no words", finding.text.id);
        assert!(catalog.contains(&format!("{}.unknown", finding.id)), "{}", finding.id);
        if !cfg!(windows) {
            assert_eq!(finding.status, Status::Unknown, "{}", finding.id);
        }
    }
}

#[test]
fn every_cleaning_rule_has_words() {
    let pc = tempfile::tempdir().unwrap();
    for profile in [
        "Users/sam/AppData/Local/Google/Chrome/User Data/Default/Preferences",
        "Users/sam/AppData/Roaming/Mozilla/Firefox/Profiles/x.default/prefs.js",
    ] {
        let file = pc.path().join(profile);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "{}").unwrap();
    }
    let catalog = Catalog::load("en").unwrap();
    let used: BTreeSet<String> = rules::all(&Locations::below(Path::new(pc.path())))
        .iter()
        .map(|rule| format!("clean.rule.{}", rule.id))
        .collect();
    let written: BTreeSet<String> =
        catalog.ids().filter(|id| id.starts_with("clean.rule.")).map(str::to_owned).collect();
    assert_eq!(used, written);
}

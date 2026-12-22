//! What the app knows about its checks and cleaning rules fits together.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;

use hu_cleaner::{Locations, rules};
use hu_core::{Area, Catalog, Finding, Module, Status, TextRef, UndoSupport};
use huter_desktop::checks::Checks;
use huter_desktop::fixes::{NEEDS_YOU, attach, fix_for};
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

/// Advice without a button leaves the person alone with it, so each one is either
/// a change that Hüter makes, or on the list of what only the person can do.
#[test]
fn every_advice_is_a_fix_or_needs_the_person() {
    let catalog = Catalog::load("en").unwrap();
    for id in catalog.ids().filter(|id| id.starts_with("checkup.")) {
        let words = catalog.words(&TextRef::new(id));
        let by_person = NEEDS_YOU.contains(&id);
        match fix_for(id) {
            Some(_) => {
                assert!(!by_person, "{id} is on both lists");
                assert!(words.will_do.is_some(), "{id} doesn't say what will happen");
                let button = words.button.unwrap_or_default();
                assert!(!button.is_empty() && !button.starts_with("Open"), "{id}: {button}");
            }
            None => assert_eq!(by_person, words.will_do.is_some(), "{id}"),
        }
    }
}

#[test]
fn every_fix_can_be_offered() {
    let catalog = Catalog::load("en").unwrap();
    let ids: Vec<&str> = catalog.ids().filter(|id| fix_for(id).is_some()).collect();
    let findings = ids
        .iter()
        .map(|id| Finding::new(*id, Module::Protect, Area::Protection, Status::Attention, *id))
        .collect();
    let findings = attach(findings);
    for finding in &findings {
        let fix = finding.fix.as_ref().unwrap_or_else(|| panic!("{} has no offer", finding.id));
        // What the button does has to match what the words promise.
        let words = catalog.words(&finding.text).will_do.unwrap();
        assert_eq!(fix.undo == UndoSupport::Full, words.contains("You can undo this."), "{words}");
        assert_eq!(fix.needs.restart, words.contains("after a restart"), "{words}");
    }
    assert_eq!(findings.len(), 24);
}

/// A button opens a page of Windows' Settings, or makes the change itself.
#[test]
fn every_button_does_something() {
    let catalog = Catalog::load("en").unwrap();
    for id in catalog.ids().filter(|id| id.starts_with("checkup.")) {
        let check = id.rsplit_once('.').unwrap().0;
        let does = fix_for(id).is_some() || hu_checkup::settings_page(check).is_some();
        let button = catalog.words(&TextRef::new(id)).button;
        assert!(button.is_none() || does, "{id} has a button that does nothing");
    }
}

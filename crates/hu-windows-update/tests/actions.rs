//! Installing on a pretend PC, run the way the service runs it.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use hu_core::UndoState;
use hu_fix::{Applied, Approval, Engine, Journal, Problem};
use hu_windows_update::fake::{Fake, update};
use hu_windows_update::{Hold, WindowsUpdates, actions};
use serde_json::{Value, json};
use tempfile::TempDir;

const INSTALL: &str = "windows.install-update";
const ID: &str = "3f2504e0-4f89-11d3-9a0c-0305e82c3301";
const TITLE: &str = "2026-12 Security Update (KB5000000)";

fn pc(fake: Fake) -> (Arc<Fake>, Engine, TempDir) {
    let fake = Arc::new(fake);
    let windows: Arc<dyn WindowsUpdates> = fake.clone();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&windows), Journal::open(folder.path()).unwrap());
    (fake, engine, folder)
}

fn offering_one() -> Fake {
    Fake { offered: vec![update(ID, TITLE)], ..Fake::default() }
}

fn which() -> Value {
    json!({ "id": ID, "revision": 1, "title": TITLE })
}

fn installed(fake: &Fake) -> Vec<String> {
    fake.installed.lock().unwrap().clone()
}

#[test]
fn an_update_is_installed_once_and_stays_in_the_history_without_a_way_back() {
    let (fake, engine, _folder) = pc(offering_one());
    assert_eq!(engine.actions().about(INSTALL, &which()).unwrap().approval, Approval::ToUndo);
    assert!(matches!(engine.apply(INSTALL, &which(), ""), Ok(Applied::Changed(_))));
    assert_eq!(engine.apply(INSTALL, &which(), ""), Ok(Applied::AlreadyDone));
    assert_eq!(installed(&fake), [ID]);

    let history = engine.history().unwrap();
    assert_eq!(history.len(), 1);
    assert!(matches!(history[0].undo, UndoState::NotPossible { .. }));
    let words = hu_core::Catalog::load("en").unwrap();
    assert!(words.words(&history[0].text).title.contains(TITLE));
    assert!(words.contains("windows-update.cut-off"));

    let outcome =
        engine.actions().look("windows.update-outcome", &json!({ "id": ID, "revision": 1 }));
    assert_eq!(outcome, Ok(json!("installed")));
}

#[test]
fn a_restart_that_is_needed_is_told_apart_from_being_installed() {
    let fake = Fake { after_restart: vec![ID.to_owned()], ..offering_one() };
    let (_, engine, _folder) = pc(fake);
    engine.apply(INSTALL, &which(), "").unwrap();
    let outcome =
        engine.actions().look("windows.update-outcome", &json!({ "id": ID, "revision": 1 }));
    assert_eq!(outcome, Ok(json!("after-restart")));
}

#[test]
fn what_hueter_may_not_install_is_refused_whatever_the_app_listed() {
    type Change = fn(&mut hu_windows_update::Candidate);
    let changes: [(&str, Change); 3] = [
        ("new version", |u| u.upgrade = true),
        ("licence", |u| u.licence_waiting = true),
        ("question", |u| u.asks_questions = true),
    ];
    for (what, change) in changes {
        let mut offered = update(ID, TITLE);
        change(&mut offered);
        let (fake, engine, _folder) = pc(Fake { offered: vec![offered], ..Fake::default() });
        assert!(
            matches!(engine.apply(INSTALL, &which(), ""), Err(Problem::Failed { .. })),
            "{what}"
        );
        assert!(installed(&fake).is_empty(), "{what}");
        assert!(engine.history().unwrap().is_empty(), "{what}");
    }
}

#[test]
fn a_driver_has_its_own_action_that_asks_every_time() {
    let mut driver = update(ID, TITLE);
    driver.software = false;
    let (fake, engine, _folder) = pc(Fake { offered: vec![driver], ..Fake::default() });
    let asks = engine.actions().about("windows.install-driver", &which()).unwrap().approval;
    assert_eq!(asks, Approval::Always);
    // Not as an update, which would skip the question.
    assert!(matches!(engine.apply(INSTALL, &which(), ""), Err(Problem::BadRequest { .. })));
    assert!(installed(&fake).is_empty());
    assert!(matches!(
        engine.apply("windows.install-driver", &which(), ""),
        Ok(Applied::Changed(_))
    ));
    assert_eq!(installed(&fake), [ID]);

    let (fake, engine, _folder) = pc(offering_one());
    let as_driver = engine.apply("windows.install-driver", &which(), "");
    assert!(matches!(as_driver, Err(Problem::BadRequest { .. })));
    assert!(installed(&fake).is_empty());
}

#[test]
fn another_name_or_revision_installs_nothing() {
    let (fake, engine, _folder) = pc(offering_one());
    let renamed = json!({ "id": ID, "revision": 1, "title": "Something else" });
    assert!(matches!(engine.apply(INSTALL, &renamed, ""), Err(Problem::BadRequest { .. })));
    let newer = json!({ "id": ID, "revision": 2, "title": TITLE });
    assert!(matches!(engine.apply(INSTALL, &newer, ""), Err(Problem::Failed { .. })));
    assert!(installed(&fake).is_empty());
    assert!(engine.history().unwrap().is_empty());
}

#[test]
fn paused_and_managed_updates_are_left_alone() {
    for (hold, expected) in [(Hold::Paused, false), (Hold::Managed, true)] {
        let (fake, engine, _folder) = pc(Fake { hold: Some(hold), ..offering_one() });
        let problem = engine.apply(INSTALL, &which(), "").unwrap_err();
        assert_eq!(problem == Problem::Managed, expected, "{hold:?}: {problem}");
        assert!(installed(&fake).is_empty());
    }
}

#[test]
fn only_an_update_id_gets_through() {
    let (fake, engine, _folder) = pc(offering_one());
    let bad = [
        json!({ "id": "*", "revision": 1, "title": TITLE }),
        json!({ "id": "3f2504e0-4f89-11d3-9a0c-0305e82c33", "revision": 1, "title": TITLE }),
        json!({ "id": "3f2504e0'4f89-11d3-9a0c-0305e82c3301", "revision": 1, "title": TITLE }),
        json!({ "id": ID, "revision": -1, "title": TITLE }),
        json!({ "id": ID, "revision": 1, "title": "" }),
        json!({ "id": ID, "revision": 1, "title": "a\nb" }),
        json!({ "id": ID, "revision": 1, "title": "x".repeat(301) }),
        json!({ "id": ID, "revision": 1, "title": TITLE, "criteria": "IsInstalled=0" }),
    ];
    for params in bad {
        assert!(
            matches!(engine.apply(INSTALL, &params, ""), Err(Problem::BadRequest { .. })),
            "{params}"
        );
    }
    assert!(installed(&fake).is_empty());
}

#[test]
fn a_cut_off_installation_stays_in_the_history_and_says_so() {
    let folder = TempDir::new().unwrap();
    let fake = Arc::new(offering_one());
    let windows: Arc<dyn WindowsUpdates> = fake.clone();
    let engine = Engine::new(actions(&windows), Journal::open(folder.path()).unwrap());
    engine.apply(INSTALL, &which(), "").unwrap();

    // The service stopped halfway: the entry says the change only started.
    let file = std::fs::read_dir(folder.path()).unwrap().next().unwrap().unwrap().path();
    let text = std::fs::read_to_string(&file).unwrap();
    let cut = text.replace("finished", "started");
    assert_ne!(cut, text);
    std::fs::write(&file, cut).unwrap();

    let engine = Engine::new(actions(&windows), Journal::open(folder.path()).unwrap());
    engine.recover().unwrap();
    let history = engine.history().unwrap();
    assert_eq!(history[0].text.id, "windows-update.cut-off");
}

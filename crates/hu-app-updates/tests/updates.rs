#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use hu_app_updates::fake::Fake;
use hu_app_updates::{Recent, UpdateApp, UpdatesCheck, WhichApp, Winget};
use hu_core::{Catalog, Check, Status, UndoState};
use hu_fix::{Actions, Applied, Engine, Journal, Problem, Tell};
use serde_json::json;
use tempfile::TempDir;

fn start(winget: Fake) -> (Arc<Fake>, Engine, TempDir) {
    let winget = Arc::new(winget);
    let action = UpdateApp(winget.clone());
    let folder = TempDir::new().unwrap();
    let journal = Journal::open(folder.path()).unwrap();
    (winget, Engine::new(Actions::new().with(action), journal), folder)
}

fn params(id: &str) -> serde_json::Value {
    json!(WhichApp { id: id.to_owned(), name: "App".to_owned() })
}

fn two_apps() -> Fake {
    Fake::new(vec![Fake::app("Maker.Notes", "Notes"), Fake::app("Maker.Player", "Player")])
}

#[test]
fn an_app_is_updated_and_noted_but_not_undone() {
    let (winget, engine, _folder) = start(two_apps());
    let told = Mutex::new(Vec::new());
    let tell = |done| told.lock().unwrap().push(done);
    let applied =
        engine.apply_telling("app.update", &params("Maker.Notes"), "updates.apps", &tell).unwrap();
    let Applied::Changed(record) = applied else { panic!("nothing to do") };
    assert!(matches!(record.undo, UndoState::NotPossible { .. }));
    assert_eq!(record.before, json!({ "installed": "1.0", "available": "1.1" }));
    assert_eq!(winget.updates().unwrap(), [Fake::app("Maker.Player", "Player")]);
    assert_eq!(*told.lock().unwrap(), [Some(0.5), None]);
    assert_eq!(engine.undo(&record.id, true), Err(Problem::TooLate));
}

#[test]
fn a_failed_update_leaves_no_note() {
    let mut winget = two_apps();
    winget.broken.push(("Maker.Notes".into(), Problem::failed("no internet")));
    let (_, engine, _folder) = start(winget);
    let result = engine.apply("app.update", &params("Maker.Notes"), "");
    assert_eq!(result, Err(Problem::failed("no internet")));
    assert!(engine.history().unwrap().is_empty());
}

#[test]
fn an_app_without_an_update_is_never_installed() {
    let (winget, engine, _folder) = start(two_apps());
    let result = engine.apply("app.update", &params("Someone.Else"), "");
    assert_eq!(result, Ok(Applied::AlreadyDone));
    assert_eq!(winget.updates().unwrap().len(), 2);
}

#[test]
fn strange_ids_are_refused() {
    let (_, engine, _folder) = start(two_apps());
    for id in ["", "Notes", "Maker.Notes --force", "..\\..\\evil.exe", "a.b/c", "Maker.\nNotes"] {
        let result = engine.apply("app.update", &params(id), "");
        assert!(matches!(result, Err(Problem::BadRequest { .. })), "{id}");
    }
}

#[test]
fn the_check_tells_none_one_many_and_unknown_apart() {
    struct Broken;
    impl Winget for Broken {
        fn updates(&self) -> Result<Vec<hu_app_updates::Update>, Problem> {
            Err(Problem::Unsupported)
        }
        fn install(&self, _: &str, _: Tell<'_>) -> Result<(), Problem> {
            Err(Problem::Unsupported)
        }
    }
    let run = |winget: Arc<dyn Winget>| UpdatesCheck(winget).run();
    let one = Fake::new(vec![Fake::app("Maker.Notes", "Notes")]);
    let catalog = Catalog::load("en").unwrap();
    for (finding, status, id) in [
        (run(Arc::new(Fake::new(vec![]))), Status::Good, "updates.apps.none"),
        (run(Arc::new(one)), Status::Attention, "updates.apps.one"),
        (run(Arc::new(two_apps())), Status::Attention, "updates.apps.some"),
        (run(Arc::new(Broken)), Status::Unknown, "updates.apps.unknown"),
    ] {
        assert_eq!((finding.status, finding.text.id.as_str()), (status, id));
        assert!(catalog.contains(id), "{id}");
    }
}

#[test]
fn a_remembered_list_never_hides_that_an_update_worked() {
    let recent = Arc::new(Recent::new(Arc::new(two_apps())));
    let folder = TempDir::new().unwrap();
    let journal = Journal::open(folder.path()).unwrap();
    let engine = Engine::new(Actions::new().with(UpdateApp(recent.clone())), journal);
    assert_eq!(recent.updates().unwrap().len(), 2);
    let applied = engine.apply("app.update", &params("Maker.Notes"), "").unwrap();
    assert!(matches!(applied, Applied::Changed(_)));
    assert_eq!(recent.updates().unwrap(), [Fake::app("Maker.Player", "Player")]);
}

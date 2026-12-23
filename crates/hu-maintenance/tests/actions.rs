//! The tasks on a pretend PC, run the way the service runs them.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use hu_core::UndoState;
use hu_fix::{Applied, Approval, Engine, Journal, Problem};
use hu_maintenance::fake::Fake;
use hu_maintenance::{FileCheck, Maintenance, RECENT_SECONDS, actions};
use serde_json::{Value, json};
use tempfile::TempDir;

const TASKS: [&str; 5] = [
    "windows.make-restore-point",
    "windows.clean-components",
    "windows.clear-update-downloads",
    "windows.check-files",
    "windows.optimize-drives",
];

fn pc() -> (Arc<Fake>, Engine, TempDir) {
    let fake = Arc::new(Fake::default());
    let windows: Arc<dyn Maintenance> = fake.clone();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&windows), Journal::open(folder.path()).unwrap());
    (fake, engine, folder)
}

#[test]
fn only_the_clean_up_that_cant_come_back_asks_an_administrator() {
    let (_, engine, _folder) = pc();
    let asks: Vec<Approval> = TASKS
        .iter()
        .map(|task| engine.actions().about(task, &Value::Null).unwrap().approval)
        .collect();
    assert_eq!(
        asks,
        [Approval::Never, Approval::Always, Approval::Never, Approval::Never, Approval::Never]
    );
    // Nothing from the app gets through to Windows' tools.
    for task in TASKS {
        let drive = json!({ "drive": "C:" });
        assert!(
            matches!(engine.apply(task, &drive, ""), Err(Problem::BadRequest { .. })),
            "{task}"
        );
    }
}

#[test]
fn every_task_runs_once_and_is_in_the_history_without_a_way_back() {
    let (fake, engine, _folder) = pc();
    for task in TASKS {
        assert!(matches!(engine.apply(task, &Value::Null, ""), Ok(Applied::Changed(_))), "{task}");
        assert_eq!(engine.apply(task, &Value::Null, ""), Ok(Applied::AlreadyDone), "{task}");
    }
    assert_eq!(fake.pc().ran, ["restore point", "components", "downloads", "files", "drives"]);
    let history = engine.history().unwrap();
    assert_eq!(history.len(), TASKS.len());
    assert!(history.iter().all(|record| matches!(record.undo, UndoState::NotPossible { .. })));
    let words = hu_core::Catalog::load("en").unwrap();
    for record in history {
        assert!(words.contains(&record.text.id), "{}", record.text.id);
    }
    for task in ["components", "downloads", "files", "drives"] {
        assert!(words.contains(&format!("maintenance.{task}.cut-off")), "{task}");
    }
}

#[test]
fn a_recent_restore_point_is_relied_on_and_an_old_one_is_not() {
    let (fake, engine, _folder) = pc();
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let make = || engine.apply("windows.make-restore-point", &Value::Null, "");

    fake.pc().newest_restore_point = Some(now - 60);
    assert_eq!(make(), Ok(Applied::AlreadyDone));
    fake.pc().newest_restore_point = Some(now - RECENT_SECONDS - 60);
    assert!(matches!(make(), Ok(Applied::Changed(_))));
}

#[test]
fn system_protection_that_is_off_is_said_and_stays_off() {
    let (fake, engine, _folder) = pc();
    fake.pc().protection_off = true;
    let problem = engine.apply("windows.make-restore-point", &Value::Null, "").unwrap_err();
    assert!(problem.to_string().contains("System Protection is off"), "{problem}");
    assert!(fake.pc().protection_off);
    assert!(engine.history().unwrap().is_empty());
}

#[test]
fn the_clean_up_waits_for_a_pending_restart() {
    let (fake, engine, _folder) = pc();
    fake.pc().restart_pending = true;
    let problem = engine.apply("windows.clean-components", &Value::Null, "").unwrap_err();
    assert!(problem.to_string().contains("Restart the PC"), "{problem}");
    assert!(fake.pc().ran.is_empty());
}

#[test]
fn the_clean_up_says_how_far_it_is() {
    let (_, engine, _folder) = pc();
    let heard = Mutex::new(Vec::new());
    engine
        .apply_telling("windows.clean-components", &Value::Null, "", &|done| {
            heard.lock().unwrap().push(done);
        })
        .unwrap();
    assert_eq!(*heard.lock().unwrap(), [Some(0.5)]);
}

#[test]
fn what_the_file_check_found_can_be_asked_and_a_pending_restart_stops_it() {
    let (fake, engine, _folder) = pc();
    let found = || engine.actions().look("windows.file-check", &Value::Null).unwrap();
    let check = || engine.apply("windows.check-files", &Value::Null, "");

    assert_eq!(found(), Value::Null);
    fake.pc().restart_pending = true;
    assert!(matches!(check(), Err(Problem::Failed { .. })));
    assert!(fake.pc().ran.is_empty());

    fake.pc().restart_pending = false;
    fake.pc().file_check = Some(FileCheck::Damaged);
    assert!(matches!(check(), Ok(Applied::Changed(_))));
    assert_eq!(found(), json!("damaged"));
}

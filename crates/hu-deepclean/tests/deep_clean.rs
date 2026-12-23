//! A whole Deep Clean on a pretend PC.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use hu_cleaner::holding::IfTaken;
use hu_cleaner::recycle_bin::RecycleBin;
use hu_cleaner::{Guard, HoldingArea, Locations, rules};
use hu_core::{ActionGroup, Area, Finding, Fix, Module, Risk, Status, UndoSupport};
use hu_deepclean::steps::{
    AppUpdates, Bin, Chore, Chores, Emptying, Health, Installed, Junk, Leftovers, Moved, Orphaned,
    Pending, Ran, Sort, Startups, SystemUpdate, SystemUpdates, Threat, Threats,
};
use hu_deepclean::{
    Choice, Engine, History, Item, Progress, Review, State, Step, StepId, Switches,
};
use hu_sysinfo::startup::{Source, Startup};

struct Pc {
    root: tempfile::TempDir,
    holding: Arc<HoldingArea>,
    emptied: Arc<AtomicU64>,
    bin_items: Arc<AtomicU64>,
    switched: Arc<Mutex<Vec<String>>>,
    /// How often the checks ran.
    checked: Arc<AtomicU64>,
    repaired: Arc<Mutex<Vec<String>>>,
    updated: Arc<Mutex<Vec<String>>>,
}

struct FakeBin {
    items: Arc<AtomicU64>,
    emptied: Arc<AtomicU64>,
}

impl Bin for FakeBin {
    fn look(&self) -> io::Result<RecycleBin> {
        let items = self.items.load(Ordering::Acquire);
        Ok(RecycleBin { items, bytes: items * 100 })
    }

    fn empty_for_good(&self) -> io::Result<()> {
        self.emptied.fetch_add(self.items.swap(0, Ordering::AcqRel), Ordering::AcqRel);
        Ok(())
    }
}

fn much_later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(40 * 24 * 60 * 60)
}

fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Every file below `folder` with its content.
fn snapshot(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(path.clone(), fs::read(path).unwrap());
            }
        }
    }
    files
}

fn startup_item(name: &str, slowed_by_ms: Option<u64>) -> hu_sysinfo::startup::Item {
    hu_sysinfo::startup::Item {
        source: Source::UserRun,
        name: name.to_owned(),
        command: format!("C:\\{name}.exe"),
        enabled: true,
        needs_admin: false,
        slowed_by_ms,
    }
}

/// One thing only the person can fix, one Hüter can, one it tries and fails
/// at, the app updates finding and one that is fine.
fn findings() -> Vec<Finding> {
    let finding =
        |id: &str, status| Finding::new(id, Module::Protect, Area::Protection, status, "checkup.x");
    let fixable = |id: &str, action: &str, undo| {
        finding(id, Status::Attention).with_fix(Fix::new(
            action,
            ActionGroup::Settings,
            Risk::Low,
            undo,
        ))
    };
    vec![
        finding("checkup.bad", Status::Attention),
        fixable("checkup.firewall", "firewall.turn-on", UndoSupport::Full),
        fixable("checkup.definitions", "defender.update-definitions", UndoSupport::None),
        fixable("checkup.stubborn", "windows.safe-setting", UndoSupport::Full),
        finding("updates.apps", Status::Attention),
        finding("checkup.ok", Status::Good),
    ]
}

fn pending(id: &str, name: &str) -> Pending {
    Pending {
        id: id.to_owned(),
        name: name.to_owned(),
        installed: "1.0".to_owned(),
        available: "2.0".to_owned(),
        fix: Fix::new("app.update", ActionGroup::Updates, Risk::Low, UndoSupport::None),
    }
}

impl Pc {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let holding = Arc::new(HoldingArea::open(&root.path().join("kept")).unwrap());
        Self {
            root,
            holding,
            emptied: Arc::default(),
            bin_items: Arc::new(AtomicU64::new(3)),
            switched: Arc::default(),
            checked: Arc::default(),
            repaired: Arc::default(),
            updated: Arc::default(),
        }
    }

    fn disk(&self) -> PathBuf {
        let disk = self.root.path().join("disk");
        fs::create_dir_all(&disk).unwrap();
        // Windows hands out temporary folders under their short names.
        fs::canonicalize(disk).unwrap()
    }

    fn temp(&self, name: &str) -> PathBuf {
        self.disk().join("Users/sam/AppData/Local/Temp").join(name)
    }

    fn engine(&self) -> Engine {
        let locations = Locations::below(&self.disk());
        let guard = Arc::new(Guard::new(&locations, &[]));
        let [junk, browser] =
            Junk::split(rules::all(&locations), guard, Arc::clone(&self.holding), much_later);
        let bin = Emptying::new(FakeBin {
            items: Arc::clone(&self.bin_items),
            emptied: Arc::clone(&self.emptied),
        });
        let switched = Arc::clone(&self.switched);
        let startups = Startups::new(
            Box::new(|| {
                Ok(Startup {
                    items: vec![startup_item("Slow", Some(4000)), startup_item("Quick", None)],
                    last_start_ms: None,
                    not_measured: None,
                })
            }),
            Box::new(move |_, name| {
                switched.lock().unwrap().push(name.to_owned());
                Ok(format!("change-{name}"))
            }),
        );
        let checked = Arc::clone(&self.checked);
        let repaired = Arc::clone(&self.repaired);
        let (repairs, health) = Health::split(
            Box::new(move || {
                checked.fetch_add(1, Ordering::AcqRel);
                Ok(findings())
            }),
            Box::new(move |finding, fix| {
                if finding.id == "checkup.stubborn" {
                    return Err("Windows kept the old setting.".to_owned());
                }
                repaired.lock().unwrap().push(fix.id.clone());
                Ok(Some(format!("change-{}", finding.id)))
            }),
        );
        let updated = Arc::clone(&self.updated);
        let updates = AppUpdates::new(
            Box::new(|| {
                Ok(vec![pending("Maker.Player", "Player"), pending("Maker.Broken", "Broken")])
            }),
            Box::new(move |app| {
                if app.id == "Maker.Broken" {
                    return Err("The download failed.".to_owned());
                }
                updated.lock().unwrap().push(app.id.clone());
                Ok(())
            }),
        );
        let steps: Vec<Box<dyn Step>> = vec![
            Box::new(health),
            Box::new(updates),
            Box::new(repairs),
            Box::new(bin),
            Box::new(browser),
            Box::new(junk),
            Box::new(startups),
        ];
        Engine::new(steps, Some(History::new(self.root.path().join("times.json"))))
    }
}

fn scan(engine: &mut Engine, switches: &Switches) -> Review {
    switches.keep_going_during_games(true);
    engine.find(switches, None, &|_| {})
}

fn item<'a>(review: &'a Review, key: &str) -> &'a Item {
    review.items.iter().find(|item| item.key == key).unwrap_or_else(|| panic!("{key}"))
}

/// What the screen sends when the person changes nothing.
fn as_offered(review: &Review) -> Vec<Choice> {
    review
        .items
        .iter()
        .map(|item| Choice {
            key: item.key.clone(),
            ticked: item.ticked,
            differing: item.differing.clone(),
        })
        .collect()
}

fn tick(choices: &mut [Choice], key: &str) {
    choices.iter_mut().find(|choice| choice.key == key).unwrap().ticked = true;
}

#[test]
fn a_scan_changes_nothing_and_only_low_risk_junk_starts_out_ticked() {
    let pc = Pc::new();
    write(&pc.temp("a.tmp"), b"junk");
    write(&pc.disk().join("Users/sam/Documents/thesis.txt"), b"years of work");
    let mut engine = pc.engine();
    let before = snapshot(&pc.disk());

    let review = scan(&mut engine, &Switches::default());

    assert_eq!(snapshot(&pc.disk()), before);
    assert!(pc.holding.batches().unwrap().is_empty());
    assert_eq!(pc.emptied.load(Ordering::Acquire), 0);
    assert!(pc.switched.lock().unwrap().is_empty());
    assert!(!review.incomplete);
    assert!(item(&review, "junk/user-temp").ticked);
    let bin = item(&review, "recycle-bin");
    assert!(!bin.ticked);
    assert_eq!(bin.count, 3);
    assert!(!item(&review, "startup/UserRun/Slow").ticked);
    assert!(review.items.iter().all(|item| item.key != "startup/UserRun/Quick"));
    assert!(!item(&review, "health/checkup.bad").ticked);
}

#[test]
fn only_what_was_ticked_happens_and_the_files_can_all_come_back() {
    let pc = Pc::new();
    write(&pc.temp("a.tmp"), b"one");
    write(&pc.temp("b.tmp"), b"two");
    let mut engine = pc.engine();
    let switches = Switches::default();
    let before = snapshot(&pc.disk());
    let review = scan(&mut engine, &switches);

    let mut choices = as_offered(&review);
    // Keys that the scan never offered, and things only the person can fix.
    choices.push(Choice { key: "junk/documents".to_owned(), ticked: true, ..Choice::default() });
    tick(&mut choices, "health/checkup.bad");
    let report = engine.apply(&review, &choices, &switches, &|_| {});

    // Two files and the two fixes that start out ticked.
    assert_eq!(report.count, 4);
    assert_eq!(report.bytes, 6);
    assert!(snapshot(&pc.disk()).is_empty());
    assert_eq!(pc.emptied.load(Ordering::Acquire), 0);
    assert!(pc.switched.lock().unwrap().is_empty());
    assert_eq!(report.changes, ["change-checkup.firewall"]);
    let steps: Vec<StepId> = report.rows.iter().map(|row| row.step).collect();
    assert_eq!(steps, [StepId::Fixes, StepId::Junk, StepId::Health]);

    for batch in report.batches {
        pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
    }
    assert_eq!(snapshot(&pc.disk()), before);
}

#[test]
fn what_the_person_ticks_themselves_is_done() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let mut choices = as_offered(&review);
    tick(&mut choices, "recycle-bin");
    tick(&mut choices, "startup/UserRun/Slow");

    let report = engine.apply(&review, &choices, &switches, &|_| {});

    assert_eq!(pc.emptied.load(Ordering::Acquire), 3);
    assert_eq!(*pc.switched.lock().unwrap(), ["Slow"]);
    assert_eq!(report.changes, ["change-checkup.firewall", "change-Slow"]);
    assert_eq!(report.count, 6);
}

#[test]
fn a_recycle_bin_that_filled_up_after_the_scan_is_left_alone() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let mut choices = as_offered(&review);
    tick(&mut choices, "recycle-bin");
    pc.bin_items.store(4, Ordering::Release);

    let report = engine.apply(&review, &choices, &switches, &|_| {});

    assert_eq!(pc.emptied.load(Ordering::Acquire), 0);
    let row = report.rows.iter().find(|row| row.step == StepId::RecycleBin).unwrap();
    assert!(matches!(row.state, State::Failed { .. }), "{:?}", row.state);
}

#[test]
fn saved_ticks_survive_a_new_scan_except_for_what_cannot_be_undone() {
    let pc = Pc::new();
    write(&pc.temp("keep.tmp"), b"not yet");
    write(&pc.temp("go.tmp"), b"junk");
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let keep = engine
        .files("junk/user-temp", 0, 10)
        .into_iter()
        .find(|line| line.paths[0].ends_with("keep.tmp"))
        .unwrap();
    let mut choices = as_offered(&review);
    choices.iter_mut().find(|c| c.key == "junk/user-temp").unwrap().differing =
        BTreeSet::from([keep.id]);
    tick(&mut choices, "recycle-bin");
    tick(&mut choices, "startup/UserRun/Slow");
    let saved = engine.save(&choices);

    // A bigger file now, so the numbers differ from last time.
    write(&pc.temp("new.tmp"), &[0; 9000]);
    let mut engine = pc.engine();
    switches.keep_going_during_games(true);
    let review = engine.find(&switches, Some(&saved), &|_| {});

    assert!(item(&review, "startup/UserRun/Slow").ticked);
    assert!(!item(&review, "recycle-bin").ticked);
    engine.apply(&review, &as_offered(&review), &switches, &|_| {});
    assert!(pc.temp("keep.tmp").exists());
    assert!(!pc.temp("go.tmp").exists());
    assert!(!pc.temp("new.tmp").exists());
}

#[test]
fn stop_ends_the_run_and_later_steps_are_not_started() {
    let pc = Pc::new();
    write(&pc.temp("a.tmp"), b"one");
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let mut choices = as_offered(&review);
    tick(&mut choices, "startup/UserRun/Slow");

    let stop = |progress: &Progress| {
        if progress.rows[0].state == State::Running {
            switches.stop();
        }
    };
    let report = engine.apply(&review, &choices, &switches, &stop);

    assert!(report.stopped);
    assert!(pc.temp("a.tmp").exists());
    assert!(pc.switched.lock().unwrap().is_empty());
    assert!(report.rows.iter().all(|row| row.state == State::Skipped), "{:?}", report.rows);
}

#[test]
fn pause_waits_until_it_is_lifted() {
    let pc = Pc::new();
    write(&pc.temp("a.tmp"), b"one");
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let choices = as_offered(&review);

    let waited = AtomicU64::new(0);
    let pause_once = |progress: &Progress| {
        if progress.rows[0].state == State::Running && waited.load(Ordering::Acquire) == 0 {
            switches.pause(true);
            waited.store(1, Ordering::Release);
        }
        if progress.paused.is_some() {
            waited.store(2, Ordering::Release);
            switches.pause(false);
        }
    };
    let report = engine.apply(&review, &choices, &switches, &pause_once);

    assert_eq!(waited.load(Ordering::Acquire), 2);
    assert!(!pc.temp("a.tmp").exists());
    assert_eq!(report.count, 3);
}

#[test]
fn earlier_runs_shape_the_estimate() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let switches = Switches::default();
    let first = Mutex::new(None);
    let estimate = |seconds: &Mutex<Option<u64>>, progress: &Progress| {
        seconds.lock().unwrap().get_or_insert(progress.seconds_left);
    };
    switches.keep_going_during_games(true);
    engine.find(&switches, None, &|p| estimate(&first, p));
    let second = Mutex::new(None);
    engine.find(&switches, None, &|p| estimate(&second, p));

    // The guess for a PC with no history is long. This one takes no time.
    assert!(first.lock().unwrap().unwrap() > 30);
    assert!(second.lock().unwrap().unwrap() <= 1, "{second:?}");
}

#[test]
fn what_the_checks_can_fix_is_offered_and_app_updates_wait_for_a_tick() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let review = scan(&mut engine, &Switches::default());

    assert!(item(&review, "fix/checkup.firewall").ticked);
    assert!(item(&review, "fix/checkup.definitions").ticked);
    assert!(!item(&review, "update/Maker.Player").ticked);
    assert!(!item(&review, "health/checkup.bad").ticked);
    // Listed app by app instead, and fixable ones only once.
    for gone in ["health/updates.apps", "health/checkup.firewall", "fix/checkup.ok"] {
        assert!(review.items.iter().all(|item| item.key != gone), "{gone}");
    }
    assert_eq!(pc.checked.load(Ordering::Acquire), 1, "the checks run once in a scan");
    assert!(pc.repaired.lock().unwrap().is_empty());
    assert!(pc.updated.lock().unwrap().is_empty());
}

#[test]
fn fixes_and_updates_happen_when_ticked_and_say_what_did_not_work() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let mut choices = as_offered(&review);
    tick(&mut choices, "update/Maker.Player");
    tick(&mut choices, "update/Maker.Broken");

    let report = engine.apply(&review, &choices, &switches, &|_| {});

    assert_eq!(*pc.repaired.lock().unwrap(), ["firewall.turn-on", "defender.update-definitions"]);
    assert_eq!(*pc.updated.lock().unwrap(), ["Maker.Player"]);
    // Only what can be undone is offered to "Undo all".
    assert_eq!(report.changes, ["change-checkup.firewall"]);
    let reasons: Vec<&str> = report.failed.iter().map(|failed| failed.reason.as_str()).collect();
    assert_eq!(reasons, ["Windows kept the old setting.", "The download failed."]);
    let steps: Vec<StepId> = report.rows.iter().map(|row| row.step).collect();
    assert_eq!(steps, [StepId::Fixes, StepId::Updates, StepId::Health]);
    assert!(report.rows.iter().all(|row| row.state == State::Done), "{:?}", report.rows);
    assert_eq!(pc.checked.load(Ordering::Acquire), 2, "and once more at the end");
}

#[test]
fn an_update_the_person_saved_as_ticked_is_not_ticked_again() {
    let pc = Pc::new();
    let mut engine = pc.engine();
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    let mut choices = as_offered(&review);
    tick(&mut choices, "update/Maker.Player");
    let saved = engine.save(&choices);

    let review = pc.engine().find(&switches, Some(&saved), &|_| {});

    assert!(!item(&review, "update/Maker.Player").ticked);
}

/// A step of tasks that writes down what it ran.
fn chores(id: StepId, tasks: &[(&str, bool)], ran: &Arc<Mutex<Vec<String>>>) -> Box<dyn Step> {
    let list: Vec<Chore> = tasks
        .iter()
        .map(|&(key, ticked)| Chore {
            key: key.to_owned(),
            text: "deep.task".into(),
            fix: Fix::new(key, ActionGroup::Cleanup, Risk::Low, UndoSupport::None),
            ticked,
        })
        .collect();
    let ran = Arc::clone(ran);
    Box::new(Chores::new(
        id,
        Box::new(move || Ok(list.clone())),
        Box::new(move |chore, tell| {
            tell(Some(0.5));
            if chore.key == "upkeep/broken" {
                return Err("Windows said no.".to_owned());
            }
            ran.lock().unwrap().push(chore.key.clone());
            Ok(if chore.key == "upkeep/files" {
                Ran { found: Some("deep.files-repaired".into()), restart: true }
            } else {
                Ran::default()
            })
        }),
    ))
}

#[test]
fn windows_tasks_run_in_their_place_and_only_when_ticked() {
    let ran = Arc::default();
    let mut engine = Engine::new(
        vec![
            chores(StepId::Drives, &[("upkeep/drives", false)], &ran),
            chores(StepId::WindowsFiles, &[("upkeep/files", true)], &ran),
            chores(StepId::Windows, &[("upkeep/downloads", true), ("upkeep/broken", true)], &ran),
            chores(StepId::RestorePoint, &[("upkeep/restore-point", true)], &ran),
        ],
        None,
    );
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    assert!(ran.lock().unwrap().is_empty(), "a scan runs nothing");

    let furthest = Mutex::new(Vec::new());
    let report = engine.apply(&review, &as_offered(&review), &switches, &|progress| {
        let row = progress.rows.iter().find(|row| row.step == StepId::Windows).unwrap();
        furthest.lock().unwrap().push((row.done, row.total));
    });

    assert_eq!(*ran.lock().unwrap(), ["upkeep/restore-point", "upkeep/downloads", "upkeep/files"]);
    let steps: Vec<StepId> = report.rows.iter().map(|row| row.step).collect();
    assert_eq!(steps, [StepId::RestorePoint, StepId::Windows, StepId::WindowsFiles]);
    assert_eq!(report.notes, ["deep.files-repaired".into()]);
    assert_eq!(report.after_restart, ["deep.task".into()]);
    assert_eq!(report.failed.len(), 1);
    assert!(report.changes.is_empty(), "nothing here can be undone");
    assert_eq!(report.count, 3);
}

#[test]
fn windows_updates_keep_their_own_ticks_and_a_needed_restart_is_told_apart() {
    let update = |id: &str, ticked| SystemUpdate {
        id: id.to_owned(),
        title: format!("Update {id}"),
        bytes: 1000,
        ticked,
        fix: Fix::new(
            "windows.install-update",
            ActionGroup::Updates,
            Risk::Medium,
            UndoSupport::None,
        ),
    };
    let asked = Arc::new(Mutex::new(Vec::new()));
    let installed = Arc::clone(&asked);
    let step = SystemUpdates::new(
        StepId::WindowsUpdates,
        Box::new(move || {
            Ok(vec![
                update("now", true),
                update("later", true),
                update("broken", true),
                update("optional", false),
            ])
        }),
        Box::new(move |update| {
            installed.lock().unwrap().push(update.id.clone());
            match update.id.as_str() {
                "later" => Ok(Installed::AfterRestart),
                "broken" => Err("The download failed.".to_owned()),
                _ => Ok(Installed::Now),
            }
        }),
    );
    let mut engine = Engine::new(vec![Box::new(step)], None);
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    assert!(item(&review, "windows-update/now").ticked);
    assert!(!item(&review, "windows-update/optional").ticked);
    assert_eq!(item(&review, "windows-update/now").bytes, 1000);

    let report = engine.apply(&review, &as_offered(&review), &switches, &|_| {});

    assert_eq!(*asked.lock().unwrap(), ["now", "later", "broken"]);
    assert_eq!(report.count, 2);
    // What a restart finishes is named on its own, and nothing is counted as freed.
    assert_eq!(report.after_restart.len(), 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.bytes, 0);
}

#[test]
fn a_flagged_file_is_never_ticked_and_only_a_ticked_one_is_moved() {
    let flagged = |id: u32, sort| Threat {
        id,
        path: format!("C:\\Users\\Sam\\file-{id}.exe"),
        rule: "Some_Rule".to_owned(),
        sort,
    };
    let moved = Arc::new(Mutex::new(Vec::new()));
    let moving = Arc::clone(&moved);
    let step = Threats::new(
        Box::new(move |_, progress| {
            progress(10);
            Ok(vec![
                flagged(0, Sort::Malware),
                flagged(1, Sort::Unwanted),
                flagged(2, Sort::ProbablyMistaken),
                flagged(3, Sort::Test),
            ])
        }),
        Box::new(move |id| {
            if id == 1 {
                return Err("It changed after the scan.".to_owned());
            }
            moving.lock().unwrap().push(id);
            Ok(())
        }),
    );
    let mut engine = Engine::new(vec![Box::new(step)], None);
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    assert_eq!(review.items.len(), 4);
    assert!(review.items.iter().all(|item| !item.ticked));
    assert_eq!(review.items[2].text.id, "deep.threat-mistaken");
    let words = hu_core::Catalog::load("en").unwrap();
    assert!(review.items.iter().all(|item| words.contains(&item.text.id)));

    let mut choices = as_offered(&review);
    for key in [&review.items[0].key, &review.items[1].key] {
        tick(&mut choices, key);
    }
    let report = engine.apply(&review, &choices, &switches, &|_| {});

    assert_eq!(*moved.lock().unwrap(), [0]);
    assert_eq!(report.count, 1);
    assert_eq!(report.failed.len(), 1);
}

#[test]
fn a_leftover_folder_is_never_ticked_and_only_a_ticked_one_is_checked_and_moved() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let moving = Arc::clone(&asked);
    let orphan = |name: &str| Orphaned { folder: name.to_owned(), bytes: 100, files: 3 };
    let step = Leftovers::new(
        Box::new(move || Ok(vec![orphan("one"), orphan("two"), orphan("three")])),
        Box::new(move |wanted| {
            moving.lock().unwrap().extend(wanted.to_vec());
            Ok(Moved {
                files: 3,
                bytes: 100,
                stayed: vec![("two".to_owned(), "It changed.".to_owned())],
                ..Moved::default()
            })
        }),
    );
    let mut engine = Engine::new(vec![Box::new(step)], None);
    let switches = Switches::default();
    let review = scan(&mut engine, &switches);
    assert!(review.items.iter().all(|item| !item.ticked));
    let words = hu_core::Catalog::load("en").unwrap();
    assert!(review.items.iter().all(|item| words.contains(&item.text.id)));
    assert!(words.contains("deep.leftover-changed"));

    let mut choices = as_offered(&review);
    for key in ["leftover/one", "leftover/two"] {
        tick(&mut choices, key);
    }
    let report = engine.apply(&review, &choices, &switches, &|_| {});

    assert_eq!(*asked.lock().unwrap(), ["one", "two"]);
    assert_eq!((report.count, report.bytes, report.failed.len()), (3, 100, 1));
}

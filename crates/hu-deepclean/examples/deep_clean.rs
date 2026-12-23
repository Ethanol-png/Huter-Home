//! A whole Deep Clean on this PC. Without `--yes` it only scans. With `--yes`
//! it also ticks every file item that can be undone, moves those files away,
//! puts every one back, and fails if a step failed or nothing was moved. Meant
//! for a test machine: its browsers should be closed.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime};

use hu_cleaner::holding::IfTaken;
use hu_cleaner::{Guard, HoldingArea, Locations, rules};
use hu_core::{ActionGroup, Fix, Risk, UndoSupport, run_checks};
use hu_deepclean::steps::{AppUpdates, Emptying, Health, Junk, Pending, Startups, ThisBin};
use hu_deepclean::{Choice, Engine, History, Progress, Row, State, Step, Switches};
use hu_sysinfo::startup::list_this_pc;

fn print(rows: &[Row]) {
    for row in rows {
        println!("  {:?}: {:?}, {} items, {} bytes", row.step, row.state, row.count, row.bytes);
    }
}

fn failed(rows: &[Row]) -> bool {
    rows.iter().any(|row| matches!(row.state, State::Failed { .. }))
}

/// What winget offers. Not every test machine has it, so that only says why.
fn app_updates() -> Vec<Pending> {
    match hu_app_updates::this_pc().updates() {
        Ok(updates) => updates
            .into_iter()
            .map(|update| Pending {
                id: update.id,
                name: update.name,
                installed: update.installed,
                available: update.available,
                fix: Fix::new("app.update", ActionGroup::Updates, Risk::Low, UndoSupport::None),
            })
            .collect(),
        Err(problem) => {
            println!("App updates couldn't be listed: {problem}");
            Vec::new()
        }
    }
}

fn main() {
    let locations = Locations::of_this_pc();
    let folder = locations.local_app_data.clone().unwrap().join("huter-deep-example");
    let holding = Arc::new(HoldingArea::open(&folder.join("holding")).unwrap());
    let guard = Arc::new(Guard::new(&locations, &[&folder]));
    let [junk, browser] =
        Junk::split(rules::all(&locations), guard, Arc::clone(&holding), SystemTime::now);
    let startups = Startups::new(
        Box::new(|| list_this_pc().map_err(|error| error.to_string())),
        Box::new(|_, _| Err("this example changes no settings".to_owned())),
    );
    let (repairs, health) = Health::split(
        Box::new(|| {
            let checks = hu_checkup::checks(&hu_sysinfo::probe::this_pc(), None);
            Ok(run_checks(&checks))
        }),
        Box::new(|_, _| Err("this example changes no settings".to_owned())),
    );
    let updates = AppUpdates::new(
        Box::new(|| Ok(app_updates())),
        Box::new(|_| Err("this example installs nothing".to_owned())),
    );
    let steps: Vec<Box<dyn Step>> = vec![
        Box::new(repairs),
        Box::new(updates),
        Box::new(startups),
        Box::new(junk),
        Box::new(browser),
        Box::new(Emptying::new(ThisBin)),
        Box::new(health),
    ];
    let mut engine = Engine::new(steps, Some(History::new(folder.join("times.json"))));
    let switches = Switches::default();
    // A test machine has nobody in front of it.
    switches.keep_going_during_games(true);

    // What the first screen of the progress said the whole run would take.
    let said = AtomicU64::new(u64::MAX);
    let tell = |progress: &Progress| {
        let _ = said.compare_exchange(
            u64::MAX,
            progress.seconds_left,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    };
    let mut review = None;
    for run in 1..=2 {
        said.store(u64::MAX, Ordering::Release);
        let start = Instant::now();
        let found = engine.find(&switches, None, &tell);
        println!(
            "Scan {run}: expected {} s, took {:.1} s, incomplete: {}",
            said.load(Ordering::Acquire),
            start.elapsed().as_secs_f64(),
            found.incomplete
        );
        for item in &found.items {
            println!(
                "  {} ({} items, {} bytes, ticked: {}, blocked: {:?})",
                item.key, item.count, item.bytes, item.ticked, item.blocked
            );
        }
        review = Some(found);
    }
    let review = review.unwrap();
    assert!(!review.incomplete, "a step of the scan failed");

    if !std::env::args().any(|argument| argument == "--yes") {
        println!("Nothing was changed. Run with --yes to move files and put them back.");
        return;
    }
    // A fresh test machine has little junk old enough to start out ticked, so
    // tick the rest of the files too. The recycle bin can't be undone and stays.
    let choices: Vec<Choice> = review
        .items
        .iter()
        .filter(|item| item.fix.group == ActionGroup::Cleanup && item.fix.undo != UndoSupport::None)
        .map(|item| Choice { key: item.key.clone(), ticked: true, ..Choice::default() })
        .collect();
    let report = engine.apply(&review, &choices, &switches, &tell);
    println!(
        "Applied: {} files, {} bytes, {} left alone",
        report.count, report.bytes, report.left_alone
    );
    print(&report.rows);
    assert!(!failed(&report.rows), "a step failed");
    assert!(report.count > 0, "nothing was moved, so nothing was shown");

    let mut back = 0;
    for batch in report.batches {
        let restored = holding.restore(batch, None, IfTaken::Skip).unwrap();
        back += restored.files;
        for skipped in restored.skipped {
            println!("  not put back: {skipped:?}");
        }
    }
    println!("Put back {back} of {} files", report.count);
    assert_eq!(back, report.count, "not every file came back");
}

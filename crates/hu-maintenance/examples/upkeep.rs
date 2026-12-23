//! Windows' upkeep on this PC, without the service. Without `--yes` it only
//! looks. With it, it makes a restore point, clears the stored update downloads
//! and optimises the drives, and with `--components` also runs the component
//! clean-up and with `--files` the check of Windows' own files. Needs
//! administrator rights, and is meant for a test machine.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::time::Instant;

use hu_fix::{Look as _, Problem};
use hu_maintenance::{FileCheck, Upkeep, this_pc};

fn timed(what: &str, task: impl FnOnce() -> Result<(), Problem>) -> Result<(), Problem> {
    let start = Instant::now();
    let result = task();
    println!("{what}: {result:?} after {:.1} s", start.elapsed().as_secs_f64());
    result
}

fn main() {
    let asked = |name: &str| std::env::args().any(|argument| argument == name);
    let windows = this_pc();
    let look = Upkeep(windows.clone());
    let state = look.look(&()).unwrap();
    println!("{state:?}");
    if !asked("--yes") {
        println!("Nothing was changed. Run with --yes to do the upkeep.");
        return;
    }

    if state.can_restore {
        // Only System Protection may stop it: off, or keeping no points.
        if let Err(problem) = timed("Restore point", || windows.make_restore_point()) {
            assert!(problem.to_string().contains("System Protection"), "{problem}");
        } else {
            let newest = look.look(&()).unwrap().restore_point;
            assert!(newest.is_some(), "it said yes, and there is no restore point");
        }
    }
    if asked("--files") {
        let start = Instant::now();
        let found = windows.check_files().unwrap();
        println!("Windows' files: {found:?} after {:.1} s", start.elapsed().as_secs_f64());
        // A fresh Windows that can't be read means the log isn't read right.
        assert_ne!(found, FileCheck::Unknown);
        return;
    }

    timed("Update downloads", || windows.clear_downloads()).unwrap();
    timed("Drives", || windows.optimize_drives()).unwrap();
    if asked("--components") {
        let pending = windows.restart_pending().unwrap();
        if pending {
            println!("A restart is pending, so the component clean-up is left out.");
            return;
        }
        let mut furthest = 0.0_f64;
        let heard = std::sync::Mutex::new(&mut furthest);
        timed("Components", || {
            windows.clean_components(&|done| {
                if let Some(done) = done {
                    let mut furthest = heard.lock().unwrap();
                    **furthest = furthest.max(done);
                }
            })
        })
        .unwrap();
        println!("Furthest progress heard: {furthest}");
    }
}

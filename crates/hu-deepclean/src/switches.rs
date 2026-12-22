//! Pause, skip and stop, and the waiting that goes with quiet mode.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use hu_sysinfo::quiet;

use crate::progress::Paused;

/// How often to ask Windows what fills the screen.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
const NAP: Duration = Duration::from_millis(100);

/// The buttons of the progress screen. Shared between the screen and the run.
#[derive(Default)]
pub struct Switches {
    stop: AtomicBool,
    /// Ends the running step only.
    pub(crate) end_step: AtomicBool,
    pause: AtomicBool,
    /// Whether a game or a film may stop the run for a while.
    ignore_quiet: AtomicBool,
    /// The last look at the screen, and when.
    seen: Mutex<Option<(Instant, bool)>>,
}

impl Switches {
    pub fn pause(&self, paused: bool) {
        self.pause.store(paused, Ordering::Release);
    }

    pub fn skip(&self) {
        self.end_step.store(true, Ordering::Release);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.end_step.store(true, Ordering::Release);
    }

    /// Forgets the buttons of the last run.
    pub(crate) fn reset(&self) {
        for switch in [&self.stop, &self.end_step, &self.pause] {
            switch.store(false, Ordering::Release);
        }
    }

    pub fn keep_going_during_games(&self, keep_going: bool) {
        self.ignore_quiet.store(keep_going, Ordering::Release);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// Why the run should wait right now.
    pub fn paused(&self) -> Option<Paused> {
        if self.pause.load(Ordering::Acquire) {
            return Some(Paused::Asked);
        }
        if self.ignore_quiet.load(Ordering::Acquire) {
            return None;
        }
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let busy = match *seen {
            Some((at, busy)) if at.elapsed() < LOOK_AGAIN => busy,
            // Not knowing is no reason to wait.
            _ => matches!(quiet::busy(), Ok(Some(_))),
        };
        if seen.is_none_or(|(at, _)| at.elapsed() >= LOOK_AGAIN) {
            *seen = Some((Instant::now(), busy));
        }
        busy.then_some(Paused::Busy)
    }

    /// Waits for as long as the run is paused. Skip and Stop end the wait.
    pub(crate) fn wait_while_paused(&self, tell: &dyn Fn(Paused)) {
        while !self.end_step.load(Ordering::Acquire) {
            let Some(why) = self.paused() else { break };
            tell(why);
            std::thread::sleep(NAP);
        }
    }
}

/// What a step gets to work with.
pub struct Ctx<'a> {
    pub(crate) switches: &'a Switches,
    pub(crate) gate: &'a (dyn Fn() + Sync),
    pub(crate) progress: &'a (dyn Fn(u64, Option<u64>) + Sync),
}

impl Ctx<'_> {
    /// For the cleaner: stops at Skip or Stop, and waits while paused.
    pub fn with_control<T>(&self, work: impl FnOnce(&hu_cleaner::Control<'_>) -> T) -> T {
        let report = |progress: hu_cleaner::Progress| {
            (self.progress)(progress.files, progress.total_files);
        };
        let control = hu_cleaner::Control::new(&self.switches.end_step, &report).gated(self.gate);
        work(&control)
    }

    /// Call between two things that take a while. `false` means stop here.
    pub fn carry_on(&self) -> bool {
        (self.gate)();
        !self.switches.end_step.load(Ordering::Acquire)
    }

    /// How far the step is. `total` is `None` if that isn't known.
    pub fn report(&self, done: u64, total: Option<u64>) {
        (self.progress)(done, total);
    }
}

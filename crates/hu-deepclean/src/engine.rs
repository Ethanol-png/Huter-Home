//! Runs the steps one after another, and tells the screen how far it is.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use hu_cleaner::BatchId;
use hu_core::{ActionGroup, TextRef, UndoSupport};
use time::OffsetDateTime;

use crate::estimate::{self, History, Phase, Timing};
use crate::progress::{Paused, Progress, Row, State};
use crate::review::{SavedTick, StepId};
use crate::switches::{Ctx, Switches};
use crate::{Choice, Done, Failed, Item, Review, Saved, Step, plain};

pub struct Engine {
    steps: Vec<Box<dyn Step>>,
    history: Option<History>,
    /// The last apply stopped for want of a restore point.
    held: bool,
}

/// What a finished apply did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub rows: Vec<Row>,
    pub count: u64,
    pub bytes: u64,
    pub left_alone: u64,
    pub batches: Vec<BatchId>,
    pub changes: Vec<String>,
    pub failed: Vec<Failed>,
    /// What was installed or repaired and needs a restart to finish.
    pub after_restart: Vec<TextRef>,
    /// What was found out along the way.
    pub notes: Vec<TextRef>,
    /// The person stopped before the end.
    pub stopped: bool,
    /// Set if a restore point was ticked and none was made, and says why, in
    /// words for the person. Nothing after it was run. The same review can be
    /// applied again, with or without the restore point.
    pub no_restore_point: Option<String>,
}

/// Rows plus what the estimates need, behind one lock.
struct Board<'a> {
    rows: Vec<Row>,
    expected: Vec<f64>,
    started: Option<(usize, Instant)>,
    paused: Option<Paused>,
    shown: Instant,
    tell: &'a (dyn Fn(&Progress) + Sync),
}

impl Board<'_> {
    /// For counting up: at most ten times a second.
    fn show_if_due(&mut self) {
        if self.shown.elapsed() >= Duration::from_millis(100) {
            self.show();
        }
    }

    fn show(&mut self) {
        self.shown = Instant::now();
        let mut total = 0.0;
        for (index, row) in self.rows.iter_mut().enumerate() {
            row.seconds_left = match row.state {
                State::Waiting => Some(self.expected[index].round() as u64),
                State::Running => {
                    let elapsed = self.started.map_or(0.0, |(_, at)| at.elapsed().as_secs_f64());
                    let left = estimate::left(self.expected[index], elapsed, row.done, row.total);
                    Some(left.round() as u64)
                }
                State::Done | State::Skipped | State::Failed { .. } => None,
            };
            total += row.seconds_left.unwrap_or_default() as f64;
        }
        let progress = Progress {
            rows: self.rows.clone(),
            seconds_left: total.round() as u64,
            paused: self.paused,
        };
        (self.tell)(&progress);
    }
}

impl Engine {
    /// The steps run in the order of [`StepId`].
    pub fn new(mut steps: Vec<Box<dyn Step>>, history: Option<History>) -> Self {
        steps.sort_by_key(|step| step.id());
        Self { steps, history, held: false }
    }

    pub fn files(&self, key: &str, from: usize, count: usize) -> Vec<hu_cleaner::junk::Line> {
        self.steps.iter().flat_map(|step| step.files(key, from, count)).take(count).collect()
    }

    /// The scan. Changes nothing.
    pub fn find(
        &mut self,
        switches: &Switches,
        saved: Option<&Saved>,
        tell: &(dyn Fn(&Progress) + Sync),
    ) -> Review {
        switches.reset();
        self.held = false;
        let mut items = Vec::new();
        let mut incomplete = false;
        let ids: Vec<StepId> = self.steps.iter().map(|step| step.id()).collect();
        self.run(
            switches,
            Phase::Find,
            &ids,
            |_| None,
            tell,
            |step, ctx, row| {
                let found = step.find(ctx)?;
                row.count = found.iter().map(|item| item.count).sum();
                row.bytes = found.iter().map(|item| item.bytes).sum();
                items.extend(found);
                Ok(())
            },
        )
        .iter()
        .for_each(|row| incomplete |= !matches!(row.state, State::Done));
        if let Some(saved) = saved {
            self.restore(&mut items, &saved.ticks);
        }
        Review { at: OffsetDateTime::now_utc(), items, incomplete }
    }

    /// What to write down so the ticks survive the next scan.
    pub fn save(&self, choices: &[Choice]) -> Saved {
        let ticks = choices
            .iter()
            .map(|choice| SavedTick {
                key: choice.key.clone(),
                ticked: choice.ticked,
                apart: self
                    .steps
                    .iter()
                    .flat_map(|step| step.paths(&choice.key, &choice.differing))
                    .collect(),
            })
            .collect();
        Saved { at: OffsetDateTime::now_utc(), ticks }
    }

    /// Does what is ticked. Steps with nothing ticked are not run at all,
    /// except the health check, which looks at how the PC is now.
    ///
    /// The restore point comes first. If it was ticked and isn't made, nothing
    /// else runs and [`Report::no_restore_point`] says why: going on without one
    /// is for the person to choose, by applying again with it unticked.
    pub fn apply(
        &mut self,
        review: &Review,
        choices: &[Choice],
        switches: &Switches,
        tell: &(dyn Fn(&Progress) + Sync),
    ) -> Report {
        switches.reset();
        // Only what the scan offered and didn't block can be chosen.
        let allowed: BTreeMap<&str, &Item> = review
            .items
            .iter()
            .filter(|item| item.blocked.is_none() && item.fix.group != ActionGroup::NeedsYou)
            .map(|item| (item.key.as_str(), item))
            .collect();
        let chosen: Vec<(StepId, Choice)> = choices
            .iter()
            .filter(|choice| !choice.is_empty())
            .filter_map(|choice| Some((allowed.get(choice.key.as_str())?.step, choice.clone())))
            .collect();
        let ids: Vec<StepId> = self
            .steps
            .iter()
            .map(|step| step.id())
            .filter(|id| *id == StepId::Health || chosen.iter().any(|(step, _)| step == id))
            .collect();
        let units = |id: StepId| {
            let keys = chosen.iter().filter(|(step, _)| *step == id);
            let count = keys
                .filter_map(|(_, choice)| allowed.get(choice.key.as_str()))
                .map(|item| item.count)
                .sum::<u64>();
            (count > 0).then_some(count)
        };

        let restore_wanted = units(StepId::RestorePoint).is_some();
        // The person was told there is no restore point, and unticked it.
        let went_without = std::mem::take(&mut self.held) && !restore_wanted;
        let mut done = Done::default();
        let mut batches = Vec::new();
        let rows = self.run(switches, Phase::Apply, &ids, units, tell, |step, ctx, row| {
            let mine: Vec<Choice> = chosen
                .iter()
                .filter(|(id, _)| *id == step.id())
                .map(|(_, choice)| choice.clone())
                .collect();
            let result = step.apply(&mine, ctx)?;
            row.count = result.count;
            row.bytes = result.bytes;
            done.count += result.count;
            done.bytes += result.bytes;
            done.left_alone += result.left_alone;
            batches.extend(result.batch);
            done.changes.extend(result.changes);
            done.failed.extend(result.failed.into_iter().map(|failed| Failed {
                reason: plain::reason(step.id(), Phase::Apply, failed.reason),
                ..failed
            }));
            done.after_restart.extend(result.after_restart);
            done.notes.extend(result.notes);
            Ok(())
        });
        let no_restore_point = rows
            .iter()
            .find(|row| restore_wanted && row.step == StepId::RestorePoint && row.count == 0)
            .filter(|_| !switches.stopped())
            .map(|row| match (&row.state, done.failed.first()) {
                (_, Some(failed)) => failed.reason.clone(),
                (State::Failed { reason }, None) => reason.clone(),
                _ => "It was skipped.".to_owned(),
            });
        self.held = no_restore_point.is_some();
        let restore_point = review.items.iter().find(|item| item.step == StepId::RestorePoint);
        if let (true, Some(item)) = (went_without, restore_point) {
            done.failed.insert(
                0,
                Failed {
                    text: item.text.clone(),
                    reason: "It couldn't be made, and you chose to go on without one.".to_owned(),
                },
            );
        }
        Report {
            rows,
            count: done.count,
            bytes: done.bytes,
            left_alone: done.left_alone,
            batches,
            changes: done.changes,
            failed: done.failed,
            after_restart: done.after_restart,
            notes: done.notes,
            stopped: switches.stopped(),
            no_restore_point,
        }
    }

    /// Puts the saved ticks on the items of a new scan. What can't be undone
    /// has to be ticked again: there may be more in it now than there was.
    fn restore(&self, items: &mut [Item], ticks: &[SavedTick]) {
        for item in items {
            let Some(tick) = ticks.iter().find(|tick| tick.key == item.key) else { continue };
            if item.blocked.is_none() && item.fix.undo != UndoSupport::None {
                item.ticked = tick.ticked;
                item.differing =
                    self.steps.iter().flat_map(|step| step.ids(&tick.key, &tick.apart)).collect();
            }
        }
    }

    fn run(
        &mut self,
        switches: &Switches,
        phase: Phase,
        ids: &[StepId],
        units: impl Fn(StepId) -> Option<u64>,
        tell: &(dyn Fn(&Progress) + Sync),
        mut work: impl FnMut(&mut dyn Step, &Ctx<'_>, &mut Row) -> Result<(), String>,
    ) -> Vec<Row> {
        let past = self.history.as_ref().map(History::read).unwrap_or_default();
        let board = Mutex::new(Board {
            rows: ids
                .iter()
                .map(|&step| Row {
                    step,
                    state: State::Waiting,
                    done: 0,
                    total: units(step),
                    seconds_left: None,
                    count: 0,
                    bytes: 0,
                })
                .collect(),
            expected: ids
                .iter()
                .map(|&step| estimate::seconds(&past, step, phase, units(step)))
                .collect(),
            started: None,
            paused: None,
            shown: Instant::now(),
            tell,
        });
        let lock = || board.lock().unwrap_or_else(PoisonError::into_inner);
        lock().show();

        let steps = self.steps.iter_mut().filter(|step| ids.contains(&step.id()));
        for (index, step) in steps.enumerate() {
            if switches.stopped() {
                break;
            }
            switches.end_step.store(false, Ordering::Release);
            {
                let mut board = lock();
                board.rows[index].state = State::Running;
                board.started = Some((index, Instant::now()));
                board.show();
            }
            let progress = |done: u64, total: Option<u64>| {
                let mut board = lock();
                board.rows[index].done = done;
                board.rows[index].total = total.or(board.rows[index].total);
                board.paused = None;
                board.show_if_due();
            };
            let gate = || {
                let waited = Mutex::new(false);
                switches.wait_while_paused(&|why| {
                    let mut board = lock();
                    if board.paused != Some(why) {
                        board.paused = Some(why);
                        board.show();
                    }
                    *waited.lock().unwrap_or_else(PoisonError::into_inner) = true;
                });
                if *waited.lock().unwrap_or_else(PoisonError::into_inner) {
                    let mut board = lock();
                    board.paused = None;
                    board.show();
                }
            };
            let ctx = Ctx { switches, gate: &gate, progress: &progress };
            let mut row = lock().rows[index].clone();
            let start = Instant::now();
            let result = {
                let _quietly = hu_sysinfo::quiet::in_background();
                work(step.as_mut(), &ctx, &mut row)
            };
            let skipped = switches.end_step.load(Ordering::Acquire);
            {
                let mut board = lock();
                row.done = board.rows[index].done;
                row.total = board.rows[index].total;
                row.state = match result {
                    Err(reason) => {
                        State::Failed { reason: plain::reason(step.id(), phase, reason) }
                    }
                    Ok(()) if skipped => State::Skipped,
                    Ok(()) => State::Done,
                };
                board.rows[index] = row.clone();
                board.started = None;
                board.paused = None;
                board.show();
            }
            // A restore point was asked for and there is none, so nothing that
            // comes after it may happen.
            let without = phase == Phase::Apply
                && row.step == StepId::RestorePoint
                && units(row.step).is_some()
                && row.count == 0;
            // A step that was cut short says nothing about how long it takes.
            if let (Some(history), State::Done, false) = (&self.history, &row.state, without) {
                let _ = history.add(Timing {
                    step: row.step,
                    phase,
                    // What was known up front, as the next guess asks by that.
                    units: units(step.id()).or(row.total).unwrap_or(row.count),
                    seconds: start.elapsed().as_secs_f64(),
                });
            }
            if without {
                break;
            }
        }

        let mut board = lock();
        for row in &mut board.rows {
            if matches!(row.state, State::Waiting) {
                row.state = State::Skipped;
            }
        }
        board.show();
        board.rows.clone()
    }
}

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use hu_core::{UndoRecord, UndoState, UndoSupport};
use serde_json::Value;
use time::OffsetDateTime;

use crate::actions::AnyAction;
use crate::{Actions, Approval, Entry, Journal, Problem, Stage, Tell};

/// How a change ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    Changed(Box<UndoRecord>),
    /// The setting already was what the action is for.
    AlreadyDone,
}

/// Runs actions one at a time and keeps the undo history.
pub struct Engine {
    actions: Actions,
    /// Held for as long as a change or an undo takes, so that two can't read the
    /// same "before" and then undo each other wrongly.
    changing: Mutex<()>,
    /// Held only while the history is read or written, so that it can still be
    /// shown during a long change.
    journal: Mutex<Journal>,
    /// The id of the change being made right now, which isn't history yet.
    running: Mutex<Option<String>>,
}

/// Marks a change as running for as long as this lives.
struct Running<'a>(&'a Engine);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.running() = None;
    }
}

impl Engine {
    pub fn new(actions: Actions, journal: Journal) -> Self {
        Self {
            actions,
            changing: Mutex::new(()),
            journal: Mutex::new(journal),
            running: Mutex::new(None),
        }
    }

    pub fn actions(&self) -> &Actions {
        &self.actions
    }

    /// Whether there is nothing to change. Only reads.
    pub fn is_done(&self, name: &str, params: &Value) -> Result<bool, Problem> {
        let action = self.actions.action(name)?;
        action.about(params)?;
        action.is_done(params, &action.read(params)?)
    }

    /// Makes a change the person approved. `finding` is the id of the finding it
    /// fixes, or empty.
    pub fn apply(&self, name: &str, params: &Value, finding: &str) -> Result<Applied, Problem> {
        self.apply_telling(name, params, finding, &|_| ())
    }

    /// The same, for a change that takes long. `tell` hears how far it is.
    pub fn apply_telling(
        &self,
        name: &str,
        params: &Value,
        finding: &str,
        tell: Tell<'_>,
    ) -> Result<Applied, Problem> {
        let action = self.actions.action(name)?;
        let about = action.about(params)?;
        let _one = self.one_at_a_time()?;

        let before = action.read(params)?;
        if action.is_done(params, &before)? {
            return Ok(Applied::AlreadyDone);
        }

        let fix = action.offer(params)?;
        let id = self.journal().new_id();
        let mut record = UndoRecord::new(id, &fix, finding, about.done, before, Value::Null);
        if about.undo == UndoSupport::None {
            record.undo = UndoState::NotPossible { reason: "fix.no-way-back".into() };
        }
        let mut entry = Entry { stage: Stage::Started, params: params.clone(), record };
        *self.running() = Some(entry.record.id.clone());
        let _running = Running(self);
        self.journal().write(&entry).map_err(journal_problem)?;

        let problem = match action.apply(params, &entry.record.before, tell) {
            Err(problem) => Some(problem),
            Ok(()) => match action.read(params).and_then(|now| {
                let done = action.is_done(params, &now)?;
                entry.record.after = now;
                Ok(done)
            }) {
                Ok(true) => None,
                Ok(false) => Some(Problem::DidNotStick),
                Err(problem) => Some(problem),
            },
        };
        if let Some(problem) = problem {
            return Err(self.back_out(action, entry, problem));
        }

        entry.stage = Stage::Finished;
        self.journal().write(&entry).map_err(journal_problem)?;
        Ok(Applied::Changed(Box::new(entry.record)))
    }

    /// Cleans up after a change that failed, so that "it didn't work" means that
    /// nothing changed. If that isn't possible, the change stays in the history.
    fn back_out(&self, action: &dyn AnyAction, mut entry: Entry, problem: Problem) -> Problem {
        let unchanged = |entry: &Entry| {
            let now = action.read(&entry.params)?;
            action.same(&now, &entry.record.before)
        };
        let clean = unchanged(&entry).unwrap_or(false)
            || (action.restore(&entry.params, &entry.record.before).is_ok()
                && unchanged(&entry).unwrap_or(false));
        if clean {
            // If this fails, the next start sees that nothing changed.
            let _ = self.journal().remove(&entry.record.id);
            return problem;
        }
        entry.stage = Stage::Finished;
        entry.record.after = action.read(&entry.params).unwrap_or(Value::Null);
        let _ = self.journal().write(&entry);
        Problem::HalfDone { detail: problem.to_string() }
    }

    /// Puts a change back. If the setting was changed again in the meantime it
    /// is left alone, unless `anyway` is set.
    pub fn undo(&self, id: &str, anyway: bool) -> Result<UndoRecord, Problem> {
        let _one = self.one_at_a_time()?;
        let mut entry = self.entry(id)?;
        let now = OffsetDateTime::now_utc();
        if !entry.record.can_undo(now) {
            return Err(Problem::TooLate);
        }
        let action = self.actions.action(&entry.record.fix_id)?;
        // The entry may have been written by an older version with looser rules.
        action.about(&entry.params)?;

        let current = action.read(&entry.params)?;
        if !action.same(&current, &entry.record.before)? {
            let ours = action.same(&current, &entry.record.after).unwrap_or(false);
            if !ours && !anyway {
                return Err(Problem::ChangedSince);
            }
            action.restore(&entry.params, &entry.record.before)?;
            let restored = action.read(&entry.params)?;
            if !action.same(&restored, &entry.record.before)? {
                return Err(Problem::DidNotStick);
            }
        }
        entry.record.undo = UndoState::Undone { at: now };
        self.journal().write(&entry).map_err(journal_problem)?;
        Ok(entry.record)
    }

    /// Every change, newest first. One that is still being made isn't in it yet.
    pub fn history(&self) -> Result<Vec<UndoRecord>, Problem> {
        // Held while reading, so that no change can start in between.
        let running = self.running();
        let entries = self.journal().all().map_err(journal_problem)?;
        let records = entries.into_iter().map(|entry| entry.record);
        Ok(records.filter(|record| Some(&record.id) != running.as_ref()).collect())
    }

    /// What undoing a change needs. Fails if it can't be undone. Only reads.
    pub fn approval_to_undo(&self, id: &str) -> Result<Approval, Problem> {
        let entry = self.entry(id)?;
        if !entry.record.can_undo(OffsetDateTime::now_utc()) {
            return Err(Problem::TooLate);
        }
        Ok(self.actions.about(&entry.record.fix_id, &entry.params)?.approval)
    }

    pub fn entry(&self, id: &str) -> Result<Entry, Problem> {
        self.journal()
            .read(id)
            .map_err(journal_problem)?
            .ok_or_else(|| Problem::bad_request("there is no such change"))
    }

    /// Sorts out changes that were interrupted, such as by a power cut. Call it
    /// once at the start.
    pub fn recover(&self) -> Result<(), Problem> {
        let _one = self.one_at_a_time()?;
        let journal = self.journal();
        for mut entry in journal.all().map_err(journal_problem)? {
            if entry.stage != Stage::Started {
                continue;
            }
            let Ok(action) = self.actions.action(&entry.record.fix_id) else { continue };
            // What can't be seen afterwards stays, and says that it was cut off.
            if let Some(words) = action.interrupted(&entry.params) {
                entry.stage = Stage::Finished;
                entry.record.text = words;
                journal.write(&entry).map_err(journal_problem)?;
                continue;
            }
            let Ok(now) = action.read(&entry.params) else { continue };
            if action.same(&now, &entry.record.before).unwrap_or(false) {
                journal.remove(&entry.record.id).map_err(journal_problem)?;
            } else {
                entry.stage = Stage::Finished;
                entry.record.after = now;
                journal.write(&entry).map_err(journal_problem)?;
            }
        }
        Ok(())
    }

    /// A panic in one action doesn't break the journal: every write to it is
    /// whole or didn't happen.
    fn journal(&self) -> MutexGuard<'_, Journal> {
        self.journal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn running(&self) -> MutexGuard<'_, Option<String>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A change can take half an hour, so a second one is turned away rather than
    /// left waiting with its screen.
    fn one_at_a_time(&self) -> Result<MutexGuard<'_, ()>, Problem> {
        match self.changing.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(broken)) => Ok(broken.into_inner()),
            Err(TryLockError::WouldBlock) => Err(Problem::Busy),
        }
    }
}

fn journal_problem(error: std::io::Error) -> Problem {
    Problem::failed(format!("the undo history can't be used: {error}"))
}

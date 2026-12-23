//! A Windows Update that exists only in memory, for tests.

use std::sync::{Mutex, PoisonError};

use hu_fix::{Problem, Tell};

use crate::{Allow, Candidate, Hold, Outcome, WindowsUpdates};

/// What is offered, and what was asked of it.
#[derive(Default)]
pub struct Fake {
    pub offered: Vec<Candidate>,
    pub hold: Option<Hold>,
    /// Updates whose id is here finish at the next restart.
    pub after_restart: Vec<String>,
    /// Ids that were installed, in order.
    pub installed: Mutex<Vec<String>>,
}

/// A small, ordinary update.
pub fn update(id: &str, title: &str) -> Candidate {
    Candidate {
        id: id.to_owned(),
        revision: 1,
        title: title.to_owned(),
        bytes: 1024,
        software: true,
        upgrade: false,
        licence_waiting: false,
        asks_questions: false,
        always_restarts: false,
        automatic: true,
        optional: false,
    }
}

impl WindowsUpdates for Fake {
    fn hold(&self) -> Result<Option<Hold>, Problem> {
        Ok(self.hold)
    }

    fn pending(&self) -> Result<Vec<Candidate>, Problem> {
        Ok(self.offered.clone())
    }

    fn install(
        &self,
        id: &str,
        revision: i32,
        allow: Allow<'_>,
        _: Tell<'_>,
    ) -> Result<Outcome, Problem> {
        let update = self
            .offered
            .iter()
            .find(|update| update.id.eq_ignore_ascii_case(id) && update.revision == revision)
            .ok_or_else(|| Problem::failed("Windows no longer offers this update"))?;
        allow(update)?;
        self.installed.lock().unwrap_or_else(PoisonError::into_inner).push(update.id.clone());
        Ok(if self.after_restart.contains(&update.id) {
            Outcome::AfterRestart
        } else {
            Outcome::Installed
        })
    }
}

//! A pretend package manager for tests, here and in other crates.

use std::sync::{Mutex, PoisonError};

use hu_fix::Problem;

use crate::{Progress, Update, Winget};

pub struct Fake {
    updates: Mutex<Vec<Update>>,
    /// Apps whose update fails, with the reason.
    pub broken: Vec<(String, Problem)>,
}

impl Fake {
    pub fn new(updates: Vec<Update>) -> Self {
        Self { updates: Mutex::new(updates), broken: Vec::new() }
    }

    /// An app that goes from version 1.0 to 1.1.
    pub fn app(id: &str, name: &str) -> Update {
        Update {
            id: id.to_owned(),
            name: name.to_owned(),
            publisher: "Someone".to_owned(),
            installed: "1.0".to_owned(),
            available: "1.1".to_owned(),
        }
    }
}

impl Winget for Fake {
    fn updates(&self) -> Result<Vec<Update>, Problem> {
        Ok(self.updates.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }

    fn install(&self, id: &str, progress: &mut dyn FnMut(Progress)) -> Result<(), Problem> {
        progress(Progress::Waiting);
        progress(Progress::Downloading { done: 0.5 });
        if let Some((_, problem)) = self.broken.iter().find(|(broken, _)| broken == id) {
            return Err(problem.clone());
        }
        progress(Progress::Installing);
        let mut updates = self.updates.lock().unwrap_or_else(PoisonError::into_inner);
        updates.retain(|update| update.id != id);
        Ok(())
    }
}

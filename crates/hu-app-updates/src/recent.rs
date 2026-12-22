use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use hu_fix::{Problem, Tell};

use crate::{Update, Winget};

/// Remembers the list for half an hour, because looking takes a while. After an
/// update it looks again.
pub struct Recent {
    winget: Arc<dyn Winget>,
    /// Locked while it looks, so that two screens don't look at the same time.
    last: Mutex<Option<(Instant, Vec<Update>)>>,
}

impl Recent {
    const KEEP: Duration = Duration::from_secs(30 * 60);

    pub fn new(winget: Arc<dyn Winget>) -> Self {
        Self { winget, last: Mutex::new(None) }
    }

    /// Looks again next time.
    pub fn forget(&self) {
        *self.last() = None;
    }

    fn last(&self) -> MutexGuard<'_, Option<(Instant, Vec<Update>)>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Winget for Recent {
    fn updates(&self) -> Result<Vec<Update>, Problem> {
        let mut last = self.last();
        if let Some((at, updates)) = &*last
            && at.elapsed() < Self::KEEP
        {
            return Ok(updates.clone());
        }
        let updates = self.winget.updates()?;
        *last = Some((Instant::now(), updates.clone()));
        Ok(updates)
    }

    fn install(&self, id: &str, tell: Tell<'_>) -> Result<(), Problem> {
        let result = self.winget.install(id, tell);
        self.forget();
        result
    }
}

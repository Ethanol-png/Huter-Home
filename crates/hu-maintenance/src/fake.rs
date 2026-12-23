//! A pretend PC, for tests here and in the crates that use this one.

use std::sync::{Mutex, MutexGuard, PoisonError};

use hu_fix::{Problem, Tell};
use time::OffsetDateTime;

use crate::{FileCheck, Maintenance};

#[derive(Debug, Default)]
pub struct Pc {
    pub newest_restore_point: Option<i64>,
    pub protection_off: bool,
    pub restart_pending: bool,
    /// What the next check of Windows' files finds. Nothing damaged if unset.
    pub file_check: Option<FileCheck>,
    /// The tasks that ran, in order.
    pub ran: Vec<&'static str>,
}

#[derive(Debug, Default)]
pub struct Fake(Mutex<Pc>);

impl Fake {
    pub fn pc(&self) -> MutexGuard<'_, Pc> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(&self, task: &'static str) -> Result<(), Problem> {
        self.pc().ran.push(task);
        Ok(())
    }
}

impl Maintenance for Fake {
    fn newest_restore_point(&self) -> Result<Option<i64>, Problem> {
        Ok(self.pc().newest_restore_point)
    }

    fn make_restore_point(&self) -> Result<(), Problem> {
        if self.pc().protection_off {
            return Err(Problem::failed("System Protection is off"));
        }
        self.pc().newest_restore_point = Some(OffsetDateTime::now_utc().unix_timestamp());
        self.note("restore point")
    }

    fn restart_pending(&self) -> Result<bool, Problem> {
        Ok(self.pc().restart_pending)
    }

    fn clean_components(&self, tell: Tell<'_>) -> Result<(), Problem> {
        tell(Some(0.5));
        self.note("components")
    }

    fn clear_downloads(&self) -> Result<(), Problem> {
        self.note("downloads")
    }

    fn check_files(&self) -> Result<FileCheck, Problem> {
        self.note("files")?;
        Ok(self.pc().file_check.unwrap_or(FileCheck::Intact))
    }

    fn optimize_drives(&self) -> Result<(), Problem> {
        self.note("drives")
    }
}

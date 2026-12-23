use std::sync::Arc;

#[cfg(windows)]
use crate::windows::ThisPc;

use crate::WindowsUpdates;

/// Windows Update on this PC. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn WindowsUpdates> {
    Arc::new(ThisPc)
}

#[cfg(not(windows))]
struct ThisPc;

#[cfg(not(windows))]
impl WindowsUpdates for ThisPc {
    fn hold(&self) -> Result<Option<crate::Hold>, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn pending(&self) -> Result<Vec<crate::Candidate>, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn install(
        &self,
        _: &str,
        _: i32,
        _: crate::Allow<'_>,
        _: hu_fix::Tell<'_>,
    ) -> Result<crate::Outcome, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
}

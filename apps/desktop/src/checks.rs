use std::sync::Arc;

use hu_backup::record::LastBackupCheck;
use hu_core::{Check, Finding, run_checks};

use crate::modules::backup;

/// Every check the overview runs. A module adds its own in [`Checks::all`].
#[derive(Clone, Default)]
pub struct Checks(Arc<Vec<Box<dyn Check>>>);

impl Checks {
    pub fn new(checks: Vec<Box<dyn Check>>) -> Self {
        Self(Arc::new(checks))
    }

    /// The checks of the released app.
    pub fn all() -> Self {
        Self::new(vec![Box::new(LastBackupCheck { record: backup::record_file() })])
    }

    pub fn run(&self) -> Vec<Finding> {
        run_checks(&self.0)
    }
}

use std::sync::Arc;

use hu_core::{Check, Finding, run_checks};

/// Every check the overview runs. A module adds its own in [`Checks::all`].
#[derive(Clone, Default)]
pub struct Checks(Arc<Vec<Box<dyn Check>>>);

impl Checks {
    pub fn new(checks: Vec<Box<dyn Check>>) -> Self {
        Self(Arc::new(checks))
    }

    /// The checks of the released app. While this is empty, the overview says
    /// that nothing has been checked; it never makes up a result.
    pub fn all() -> Self {
        Self::new(Vec::new())
    }

    pub fn run(&self) -> Vec<Finding> {
        run_checks(&self.0)
    }
}

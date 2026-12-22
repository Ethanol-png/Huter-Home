use std::sync::Arc;

use hu_core::{Check, Finding, run_checks};
use hu_netscan::checks::{NewDevicesCheck, OpenDoorsCheck};

use crate::modules::network::devices_file;

/// Every check the overview runs. A module adds its own in [`Checks::all`].
#[derive(Clone, Default)]
pub struct Checks(Arc<Vec<Box<dyn Check>>>);

impl Checks {
    pub fn new(checks: Vec<Box<dyn Check>>) -> Self {
        Self(Arc::new(checks))
    }

    /// The checks of the released app.
    pub fn all() -> Self {
        let mut checks: Vec<Box<dyn Check>> = vec![Box::new(OpenDoorsCheck)];
        if let Some(devices) = devices_file() {
            checks.push(Box::new(NewDevicesCheck(devices)));
        }
        Self::new(checks)
    }

    pub fn run(&self) -> Vec<Finding> {
        run_checks(&self.0)
    }
}

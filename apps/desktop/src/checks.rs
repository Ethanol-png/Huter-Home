use std::sync::Arc;

use hu_checkup::Browsers;
use hu_cleaner::Locations;
use hu_core::{Check, Finding, run_checks};
use hu_sysinfo::drives::{DriveHealthCheck, FreeSpaceCheck};
use hu_sysinfo::speed::history::SpeedCheck;
use hu_sysinfo::startup::{StartupCheck, list_this_pc};

use crate::folders;

/// Every check the overview runs. A module adds its own in [`Checks::all`].
#[derive(Clone, Default)]
pub struct Checks(Arc<Vec<Box<dyn Check>>>);

impl Checks {
    pub fn new(checks: Vec<Box<dyn Check>>) -> Self {
        Self(Arc::new(checks))
    }

    /// The checks of the released app, in the order the overview lists them.
    pub fn all() -> Self {
        let probe = hu_sysinfo::probe::this_pc();
        let Locations { local_app_data, roaming_app_data, .. } = Locations::of_this_pc();
        let browsers =
            local_app_data.zip(roaming_app_data).map(|(local_app_data, roaming_app_data)| {
                Browsers { local_app_data, roaming_app_data }
            });
        let mut checks = hu_checkup::checks(&probe, browsers);
        checks.push(Box::new(DriveHealthCheck(Arc::clone(&probe))));
        checks.push(Box::new(FreeSpaceCheck(probe)));
        checks.push(Box::new(StartupCheck(list_this_pc)));
        checks.extend(folders::speed_history().map(|h| Box::new(SpeedCheck(h)) as Box<dyn Check>));
        Self::new(checks)
    }

    pub fn run(&self) -> Vec<Finding> {
        run_checks(&self.0)
    }
}

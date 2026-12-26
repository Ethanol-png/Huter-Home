use std::sync::Arc;

use hu_app_updates::UpdatesCheck;
use hu_backup::record::LastBackupCheck;
use hu_checkup::Browsers;
use hu_cleaner::Locations;
use hu_core::{Check, Finding, run_checks};
use hu_hijack::HijackCheck;
use hu_netscan::checks::{NewDevicesCheck, OpenDoorsCheck};
use hu_sysinfo::battery::BatteryCheck;
use hu_sysinfo::devices::DevicesCheck;
use hu_sysinfo::drives::{DriveHealthCheck, FreeSpaceCheck};
use hu_sysinfo::speed::history::SpeedCheck;
use hu_sysinfo::startup::{StartupCheck, list_this_pc};
use hu_watch::tools::ToolsCheck;
use hu_wifi::WifiCheck;

use crate::{fixes, folders, modules::backup};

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
        checks.push(Box::new(crate::modules::scan::LastScanCheck));
        let hosts = Locations::of_this_pc()
            .windows
            .map(|windows| windows.join("System32").join("drivers").join("etc").join("hosts"));
        checks.push(Box::new(HijackCheck { probe: Arc::clone(&probe), hosts }));
        checks.push(Box::new(ToolsCheck(Arc::clone(&probe))));
        checks.push(Box::new(crate::modules::deep::LastDeepCleanCheck));
        checks.push(Box::new(DriveHealthCheck(Arc::clone(&probe))));
        checks.push(Box::new(FreeSpaceCheck(Arc::clone(&probe))));
        checks.push(Box::new(DevicesCheck(Arc::clone(&probe))));
        if !matches!(probe.battery(), Ok(None)) {
            checks.push(Box::new(BatteryCheck(probe)));
        }
        checks.push(Box::new(StartupCheck(list_this_pc)));
        checks.push(Box::new(UpdatesCheck(fixes::app_updates())));
        checks.push(Box::new(WifiCheck::default()));
        checks.extend(folders::speed_history().map(|h| Box::new(SpeedCheck(h)) as Box<dyn Check>));
        checks.push(Box::new(OpenDoorsCheck));
        checks.extend(folders::devices().map(|d| Box::new(NewDevicesCheck(d)) as Box<dyn Check>));
        // The overview covers Windows only so far, and says Unknown elsewhere.
        let record = cfg!(windows).then(backup::record_file).flatten();
        checks.push(Box::new(LastBackupCheck { record }));
        Self::new(checks)
    }

    /// Runs every check, each on its own thread: some wait seconds for Windows
    /// to answer. The results come back in the order of the list, with the offer of
    /// a fix where Hüter has one.
    pub fn run(&self) -> Vec<Finding> {
        self.run_with(&[])
    }

    /// Also runs checks that only make sense on some PCs.
    pub fn run_with(&self, more: &[Box<dyn Check>]) -> Vec<Finding> {
        let findings = std::thread::scope(|scope| {
            let running: Vec<_> = self
                .0
                .chunks(1)
                .chain(more.chunks(1))
                .map(|check| scope.spawn(move || run_checks(check)))
                .collect();
            // `run_checks` turns a panic into a finding, so nothing gets lost.
            running.into_iter().flat_map(|check| check.join().unwrap_or_default()).collect()
        });
        fixes::attach(findings)
    }
}

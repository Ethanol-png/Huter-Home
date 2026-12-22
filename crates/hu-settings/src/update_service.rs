use std::sync::Arc;

use hu_fix::{About, Action, Problem, Reach};

use crate::{Data, Hive, Place, Windows};

/// Windows Update's own service.
const SERVICE: &str = "wuauserv";
/// "When something needs it", as on a new PC. Windows starts it by itself.
const ON_DEMAND: u32 = 3;
const DISABLED: u32 = 4;

const POLICY: Place = Place {
    hive: Hive::LocalMachine,
    key: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU",
    name: "NoAutoUpdate",
};

/// Lets Windows Update run again after its service was disabled.
pub struct TurnOnUpdates(pub Arc<dyn Windows>);

impl Action for TurnOnUpdates {
    const NAME: &'static str = "windows-update.turn-on";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    /// How the service starts.
    type State = u32;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About::protective("settings.done.windows-update"))
    }

    fn read(&self, (): &()) -> Result<u32, Problem> {
        if self.0.value(POLICY)? == Some(Data::Number(1)) {
            return Err(Problem::Managed);
        }
        self.0.service_start(SERVICE)
    }

    fn is_done(&self, (): &(), now: &u32) -> bool {
        *now != DISABLED
    }

    fn apply(&self, (): &(), _: &u32) -> Result<(), Problem> {
        self.0.set_service_start(SERVICE, ON_DEMAND)
    }

    fn restore(&self, (): &(), before: &u32) -> Result<(), Problem> {
        self.0.set_service_start(SERVICE, *before)
    }
}

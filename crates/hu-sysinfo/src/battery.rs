//! How much of its first capacity the battery still has.

use std::sync::Arc;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::Serialize;

use crate::probe::{BatteryReport, Charging, Probe, Read};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Battery {
    /// Percent of what it held when new. `None` if it doesn't say.
    pub health: Option<u8>,
    /// How full it is, in percent of what it holds now.
    pub charge: Option<u8>,
    pub charging: bool,
    pub design_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
}

/// `None` means the PC has no battery.
pub fn read(probe: &dyn Probe) -> Read<Option<Battery>> {
    let Some(BatteryReport { design, full, left, charging }) = probe.battery()? else {
        return Ok(None);
    };
    Ok(Some(Battery {
        health: percent(full, design),
        charge: percent(left, full),
        charging: charging == Charging::Charging,
        design_mwh: design,
        full_mwh: full,
    }))
}

/// A new battery often holds a little more than promised, which is still 100%.
fn percent(part: Option<u32>, whole: Option<u32>) -> Option<u8> {
    let (part, whole) = (u64::from(part?), u64::from(whole.filter(|whole| *whole > 0)?));
    u8::try_from((part * 100 / whole).min(100)).ok()
}

/// Is the battery worn out?
pub struct BatteryCheck(pub Arc<dyn Probe>);

/// Below this, most makers call a battery worn.
const WORN: u8 = 80;
/// Below this, it holds less than half as long as it did.
const WEAK: u8 = 50;

impl Check for BatteryCheck {
    fn id(&self) -> &str {
        "clean.battery"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Device
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let battery = match read(&*self.0) {
            Ok(Some(battery)) => battery,
            Ok(None) => return finding(Status::Info, "clean.battery.none".into()),
            Err(error) => {
                return finding(Status::Unknown, "clean.battery.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        let Some(health) = battery.health else {
            return finding(Status::Unknown, "clean.battery.unknown".into());
        };
        let (status, text) = if health < WEAK {
            (Status::Attention, "clean.battery.weak")
        } else if health < WORN {
            (Status::Info, "clean.battery.worn")
        } else {
            (Status::Good, "clean.battery.good")
        };
        finding(status, TextRef::new(text).with("health", health.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fake::Fake;

    fn pc(battery: Option<BatteryReport>) -> Fake {
        let mut pc = Fake::default();
        pc.battery = Ok(battery);
        pc
    }

    fn with(design: Option<u32>, full: Option<u32>) -> Arc<dyn Probe> {
        let charging = Charging::Discharging;
        let report = BatteryReport { design, full, left: Some(21_000), charging };
        Arc::new(pc(Some(report)))
    }

    #[test]
    fn wear_is_what_is_left_of_the_first_capacity() {
        let run = |full| BatteryCheck(with(Some(50_000), full)).run().status;
        assert_eq!(run(Some(51_200)), Status::Good);
        assert_eq!(run(Some(42_000)), Status::Good);
        assert_eq!(run(Some(39_000)), Status::Info);
        assert_eq!(run(Some(20_000)), Status::Attention);
        let battery = read(&*with(Some(50_000), Some(42_000))).unwrap().unwrap();
        assert_eq!((battery.health, battery.charge), (Some(84), Some(50)));
    }

    #[test]
    fn a_silent_battery_is_unknown_and_never_good() {
        for (design, full) in [(None, Some(1)), (Some(1), None), (Some(0), Some(1))] {
            assert_eq!(BatteryCheck(with(design, full)).run().status, Status::Unknown);
        }
        assert_eq!(BatteryCheck(Arc::new(Fake::default())).run().status, Status::Unknown);
    }

    #[test]
    fn a_desktop_pc_has_nothing_to_worry_about() {
        assert_eq!(BatteryCheck(Arc::new(pc(None))).run().status, Status::Info);
    }
}

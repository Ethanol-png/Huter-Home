//! The network's part of the overview. These checks are quick and send nothing.

use std::path::PathBuf;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};

use crate::devices::{Device, Known};
use crate::doors::{PcDoor, on_this_pc};
use crate::{Home, LookError};

/// Devices the person hasn't said they know. Goes by the last look around.
pub struct NewDevicesCheck(pub PathBuf);

impl Check for NewDevicesCheck {
    fn id(&self) -> &str {
        "network.devices"
    }
    fn module(&self) -> Module {
        Module::Network
    }
    fn area(&self) -> Area {
        Area::Network
    }
    fn run(&self) -> Finding {
        let devices =
            Home::look().ok().and_then(|home| Some(Known::load(&self.0).ok()?.devices(&home)));
        devices_finding(self, devices.as_deref())
    }
}

fn devices_finding(check: &dyn Check, devices: Option<&[Device]>) -> Finding {
    let finding =
        |status, text| Finding::new(check.id(), check.module(), check.area(), status, text);
    let Some(devices) = devices else {
        return finding(Status::Unknown, TextRef::new("network.devices.unknown"));
    };
    if devices.is_empty() {
        return finding(Status::Unknown, TextRef::new("network.devices.not-looked"));
    }
    let new: Vec<_> = devices.iter().filter(|d| d.new).collect();
    let count = |n: usize| n.to_string();
    let result = match new.len() {
        0 => {
            let text = TextRef::new("network.devices.known").with("count", count(devices.len()));
            return finding(Status::Good, text);
        }
        1 => finding(Status::Attention, TextRef::new("network.devices.new-one")),
        n => {
            finding(Status::Attention, TextRef::new("network.devices.new").with("count", count(n)))
        }
    };
    new.into_iter().fold(result, |result, device| {
        let name = [&device.own_name, &device.name, &device.model, &device.maker]
            .into_iter()
            .flatten()
            .next()
            .cloned();
        let value = format!("{} ({})", name.unwrap_or_else(|| "No name".to_owned()), device.mac);
        result.with_evidence(Evidence::private("New device", value))
    })
}

/// Programs on this PC that let others in without encryption.
pub struct OpenDoorsCheck;

impl Check for OpenDoorsCheck {
    fn id(&self) -> &str {
        "network.doors"
    }
    fn module(&self) -> Module {
        Module::Network
    }
    fn area(&self) -> Area {
        Area::Network
    }
    fn run(&self) -> Finding {
        // The overview is about Windows. Elsewhere its checks say "unknown".
        let doors = if cfg!(windows) { on_this_pc() } else { Err(LookError::Unsupported) };
        doors_finding(self, doors)
    }
}

fn doors_finding(check: &dyn Check, doors: Result<Vec<PcDoor>, LookError>) -> Finding {
    let finding =
        |status, text| Finding::new(check.id(), check.module(), check.area(), status, text);
    let Ok(doors) = doors else {
        return finding(Status::Unknown, "network.doors.unknown");
    };
    let risky: Vec<_> = doors.into_iter().filter(|door| door.risky).collect();
    let (status, text) = if risky.is_empty() {
        (Status::Good, "network.doors.good")
    } else {
        (Status::Attention, "network.doors.risky")
    };
    risky.into_iter().fold(finding(status, text), |finding, door| {
        finding.with_evidence(Evidence::new(format!("Port {}", door.port), door.app))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doors::Use;
    use hu_core::Catalog;

    #[test]
    fn what_could_not_be_read_is_unknown() {
        let check = NewDevicesCheck(PathBuf::new());
        assert_eq!(devices_finding(&check, None).status, Status::Unknown);
        assert_eq!(devices_finding(&check, Some(&[])).status, Status::Unknown);
        assert_eq!(
            doors_finding(&OpenDoorsCheck, Err(LookError::Unsupported)).status,
            Status::Unknown
        );
    }

    #[test]
    fn only_risky_doors_need_attention() {
        let door = |port, risky| PcDoor {
            port,
            used_for: Use::Other,
            risky,
            app: "Something".to_owned(),
            path: None,
        };
        assert_eq!(doors_finding(&OpenDoorsCheck, Ok(vec![door(443, false)])).status, Status::Good);
        let finding = doors_finding(&OpenDoorsCheck, Ok(vec![door(443, false), door(23, true)]));
        assert_eq!(finding.status, Status::Attention);
        assert_eq!(finding.evidence.len(), 1);
    }

    #[test]
    fn every_outcome_has_words() {
        let catalog = Catalog::load("en").unwrap();
        for id in [
            "network.devices.unknown",
            "network.devices.not-looked",
            "network.devices.known",
            "network.devices.new-one",
            "network.devices.new",
            "network.doors.unknown",
            "network.doors.good",
            "network.doors.risky",
        ] {
            assert!(catalog.contains(id), "{id}");
        }
    }
}

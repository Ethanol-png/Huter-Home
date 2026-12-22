//! The drivers on this PC, and devices that don't work. Read-only: Windows
//! Update and the PC's maker are the safe places to get a driver from.

use std::collections::BTreeMap;
use std::sync::Arc;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::Serialize;

use crate::probe::{Probe, Read, Row};

/// One driver and the devices it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Driver {
    pub devices: Vec<String>,
    pub provider: String,
    pub version: String,
    /// Such as `2026-05-31`, as its maker wrote it.
    pub date: Option<String>,
    /// Came with Windows, which also keeps it up to date.
    pub from_windows: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct DeviceProblem {
    pub device: String,
    /// Windows' own number for it, as in its Device Manager.
    pub code: u32,
    pub reason: String,
}

const CIMV2: &str = r"ROOT\CIMV2";

/// Lists the drivers, oldest first, with those from Windows at the end.
pub fn drivers(probe: &dyn Probe) -> Read<Vec<Driver>> {
    let rows = probe.query(
        CIMV2,
        "SELECT DeviceName, DriverProviderName, DriverVersion, DriverDate, InfName \
         FROM Win32_PnPSignedDriver",
    )?;
    let mut drivers: BTreeMap<String, Driver> = BTreeMap::new();
    for row in &rows {
        let (Some(device), Some(file)) = (row.text("DeviceName"), row.text("InfName")) else {
            // A device without a driver of its own.
            continue;
        };
        let driver = drivers.entry(file.to_lowercase()).or_insert_with(|| Driver {
            devices: Vec::new(),
            provider: row.text("DriverProviderName").unwrap_or_default().to_owned(),
            version: row.text("DriverVersion").unwrap_or_default().to_owned(),
            date: row.text("DriverDate").and_then(date),
            // Windows renames every driver that was added later to "oem…".
            from_windows: !file.to_lowercase().starts_with("oem"),
        });
        if !driver.devices.iter().any(|other| other == device) {
            driver.devices.push(device.to_owned());
        }
    }
    let mut drivers: Vec<Driver> = drivers.into_values().collect();
    drivers.sort_by(|a, b| (a.from_windows, &a.date).cmp(&(b.from_windows, &b.date)));
    Ok(drivers)
}

/// Windows writes dates as `20260531000000.000000+000`.
pub(crate) fn date(text: &str) -> Option<String> {
    let digits = text.get(..8).filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))?;
    Some(format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..]))
}

/// The person or the PC's setup switched it off.
const SWITCHED_OFF: i64 = 22;
/// It was plugged in once and isn't now.
const NOT_CONNECTED: i64 = 45;

/// Lists the devices that Windows says don't work.
pub fn problems(probe: &dyn Probe) -> Read<Vec<DeviceProblem>> {
    let rows = probe.query(
        CIMV2,
        "SELECT Name, Description, ConfigManagerErrorCode FROM Win32_PnPEntity \
         WHERE ConfigManagerErrorCode <> 0",
    )?;
    Ok(rows.iter().filter_map(problem).collect())
}

fn problem(row: &Row) -> Option<DeviceProblem> {
    let code = row.number("ConfigManagerErrorCode")?;
    if matches!(code, 0 | SWITCHED_OFF | NOT_CONNECTED) {
        return None;
    }
    let name = row.text("Name").or_else(|| row.text("Description"));
    Some(DeviceProblem {
        device: name.filter(|name| !name.is_empty()).unwrap_or("Unknown device").to_owned(),
        code: u32::try_from(code).ok()?,
        reason: reason(code).to_owned(),
    })
}

/// From "Error codes in Device Manager in Windows" by Microsoft.
fn reason(code: i64) -> &'static str {
    match code {
        1 | 18 | 28 => "Its driver isn't installed.",
        3 | 19 | 31 | 32 | 37 | 39 => "Its driver is damaged or can't be loaded.",
        10 | 43 => "The device reported a problem and stopped.",
        12 => "It gets in the way of another device.",
        14 => "It works again after this PC restarts.",
        24 => "It isn't connected properly, or it has failed.",
        38 => "An old version of its driver is still running. Restart this PC.",
        48 => "Windows blocks its driver, because it is known to cause trouble.",
        52 => "Its driver has no valid signature, so Windows doesn't load it.",
        _ => "Windows can't use it.",
    }
}

/// Does every device work?
pub struct DevicesCheck(pub Arc<dyn Probe>);

impl Check for DevicesCheck {
    fn id(&self) -> &str {
        "clean.devices"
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
        let problems = match problems(&*self.0) {
            Ok(problems) => problems,
            Err(error) => {
                return finding(Status::Unknown, "clean.devices.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        let text = match &problems[..] {
            [] => return finding(Status::Good, "clean.devices.good".into()),
            [one] => TextRef::new("clean.devices.one").with("device", &one.device),
            more => TextRef::new("clean.devices.some").with("count", more.len().to_string()),
        };
        problems.iter().fold(finding(Status::Attention, text), |finding, problem| {
            finding.with_evidence(Evidence::new(problem.device.clone(), problem.reason.clone()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fake::{Fake, row};

    fn driver(device: &str, file: &str, date: &str) -> Row {
        row([
            ("DeviceName", device.into()),
            ("InfName", file.into()),
            ("DriverProviderName", "Maker".into()),
            ("DriverVersion", "1.2".into()),
            ("DriverDate", date.into()),
        ])
    }

    #[test]
    fn drivers_are_grouped_and_the_oldest_comes_first() {
        let nameless = row([("InfName", "oem9.inf".into())]);
        let pc = Fake::default().class(
            "Win32_PnPSignedDriver",
            Ok(vec![
                driver("Keyboard", "keyboard.inf", "20060621000000.******+***"),
                driver("Sound", "oem7.inf", "20250102000000.******+***"),
                driver("Chip A", "oem3.inf", "20190304000000.******+***"),
                driver("Chip B", "OEM3.inf", "20190304000000.******+***"),
                driver("Chip B", "oem3.inf", "20190304000000.******+***"),
                nameless,
            ]),
        );
        let drivers = drivers(&pc).unwrap();
        assert_eq!(drivers.len(), 3);
        assert_eq!(drivers[0].devices, ["Chip A", "Chip B"]);
        assert_eq!(drivers[0].date.as_deref(), Some("2019-03-04"));
        assert_eq!(drivers[1].devices, ["Sound"]);
        assert!(drivers[2].from_windows);
    }

    #[test]
    fn a_strange_date_is_no_date() {
        for text in ["", "2026", "today, really", "2026é5310", "2026-05-31"] {
            assert_eq!(date(text), None, "{text}");
        }
    }

    #[test]
    fn only_devices_that_should_work_are_problems() {
        let device = |name: &str, code: u32| {
            row([("Name", name.into()), ("ConfigManagerErrorCode", code.into())])
        };
        let run = |devices| {
            DevicesCheck(Arc::new(Fake::default().class("Win32_PnPEntity", Ok(devices)))).run()
        };
        let off = [device("Camera", 22), device("Old mouse", 45)];
        assert_eq!(run(off.to_vec()).status, Status::Good);
        let broken = run([&off[..], &[device("Printer", 28)]].concat());
        assert_eq!(broken.status, Status::Attention);
        assert_eq!(broken.text.id, "clean.devices.one");
        assert_eq!(broken.evidence.len(), 1);
        let unread = DevicesCheck(Arc::new(Fake::default())).run();
        assert_eq!(unread.status, Status::Unknown);
    }
}

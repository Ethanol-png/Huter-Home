//! One look at the PC. Only reads.

use std::collections::BTreeSet;

use hu_sysinfo::probe::{Read, Row, event_data};
use hu_sysinfo::startup::Startup;
use hu_sysinfo::{Hive, Probe};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::senses::{self, Use};
use crate::tools::{self, Tool};

const CIMV2: &str = r"ROOT\CIMV2";

/// What the watcher compares from one look to the next. Anything that couldn't
/// be read stays an error, so that "unreadable" is never taken for "gone".
#[derive(Clone, Debug)]
pub struct Look {
    pub startup: Read<Startup>,
    /// Accounts with administrator rights.
    pub admins: Read<BTreeSet<String>>,
    pub tools: Read<BTreeSet<Tool>>,
    pub uses: Read<Vec<Use>>,
    pub programs: Read<Vec<Running>>,
    pub sticks: Read<Vec<Stick>>,
    pub failed_sign_ins: Read<Vec<FailedSignIn>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub id: i64,
    pub path: String,
    /// Processor time used so far, in tenths of microseconds.
    pub used: i64,
}

/// A plugged-in removable drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stick {
    /// `E:`
    pub drive: String,
    pub label: String,
    /// Stays the same until the stick is formatted.
    pub serial: String,
}

/// Someone tried to sign in to this PC over the network and failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedSignIn {
    pub at: OffsetDateTime,
    pub address: String,
}

/// `startup` is a closure, because scheduled tasks can't come from a probe.
pub fn look(probe: &dyn Probe, startup: impl FnOnce() -> Read<Startup>) -> Look {
    let programs = programs(probe);
    let tools = programs.clone().and_then(|programs| {
        let apps = installed_apps(probe)?;
        let paths = programs.iter().map(|program| program.path.as_str());
        Ok(tools::find(paths, apps.iter().map(String::as_str)))
    });
    Look {
        startup: startup(),
        admins: admins(probe),
        tools,
        uses: senses::uses(probe),
        programs,
        sticks: sticks(probe),
        failed_sign_ins: failed_sign_ins(probe),
    }
}

pub(crate) fn programs(probe: &dyn Probe) -> Read<Vec<Running>> {
    let rows = probe.query(
        CIMV2,
        "SELECT ProcessId, Name, ExecutablePath, KernelModeTime, UserModeTime FROM Win32_Process",
    )?;
    let read = |row: &Row| {
        Some(Running {
            id: row.number("ProcessId")?,
            // Windows gives no path for programs of other accounts.
            path: row.text("ExecutablePath").or_else(|| row.text("Name"))?.to_owned(),
            used: row.number("KernelModeTime")? + row.number("UserModeTime")?,
        })
    };
    Ok(rows.iter().filter_map(read).collect())
}

/// The names in Windows' list of installed apps.
pub fn installed_apps(probe: &dyn Probe) -> Read<Vec<String>> {
    const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const APPS_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut names = Vec::new();
    for (hive, key) in
        [(Hive::LocalMachine, APPS), (Hive::LocalMachine, APPS_32), (Hive::CurrentUser, APPS)]
    {
        for app in probe.subkeys(hive, key)?.unwrap_or_default() {
            // One entry that can't be read doesn't hide the others.
            if let Ok(Some(name)) = probe.text(hive, &format!(r"{key}\{app}"), "DisplayName") {
                names.push(name);
            }
        }
    }
    Ok(names)
}

fn admins(probe: &dyn Probe) -> Read<BTreeSet<String>> {
    // The group has another name in other languages, but always this id.
    let groups = probe.query(
        CIMV2,
        "SELECT Domain, Name FROM Win32_Group WHERE LocalAccount = TRUE AND SID = 'S-1-5-32-544'",
    )?;
    let mut members = BTreeSet::new();
    for group in groups {
        let (Some(domain), Some(name)) = (group.text("Domain"), group.text("Name")) else {
            continue;
        };
        if [domain, name].iter().any(|text| text.contains(['"', '\'', '\\'])) {
            continue;
        }
        let rows = probe.query(
            CIMV2,
            &format!(
                "SELECT PartComponent FROM Win32_GroupUser WHERE GroupComponent = \
                 \"Win32_Group.Domain='{domain}',Name='{name}'\""
            ),
        )?;
        members.extend(rows.iter().filter_map(|row| account(row.text("PartComponent")?)));
    }
    Ok(members)
}

/// `\\PC\root\cimv2:Win32_UserAccount.Domain="PC",Name="sam"` is "sam".
fn account(reference: &str) -> Option<String> {
    let (_, name) = reference.rsplit_once("Name=\"")?;
    name.strip_suffix('"').map(str::to_owned)
}

/// The removable drives plugged in now.
pub fn sticks(probe: &dyn Probe) -> Read<Vec<Stick>> {
    let rows = probe.query(
        CIMV2,
        "SELECT DeviceID, VolumeName, VolumeSerialNumber FROM Win32_LogicalDisk WHERE DriveType = 2",
    )?;
    let read = |row: &Row| {
        Some(Stick {
            drive: row.text("DeviceID")?.to_owned(),
            label: row.text("VolumeName").unwrap_or_default().to_owned(),
            // An empty card reader has none.
            serial: row.text("VolumeSerialNumber")?.to_owned(),
        })
    };
    Ok(rows.iter().filter_map(read).collect())
}

/// Failed sign-ins over the network. Only administrators may read this log.
pub fn failed_sign_ins(probe: &dyn Probe) -> Read<Vec<FailedSignIn>> {
    const NETWORK: &str = "3";
    const REMOTE_DESKTOP: &str = "10";
    let events = probe.events("Security", "*[System[(EventID=4625)]]", 200)?;
    let read = |xml: &String| {
        let kind = event_data(xml, "LogonType")?;
        let address = event_data(xml, "IpAddress")?;
        let from_outside = [NETWORK, REMOTE_DESKTOP].contains(&kind.as_str())
            && !["-", "", "127.0.0.1", "::1"].contains(&address.as_str());
        from_outside.then_some(FailedSignIn { at: event_time(xml)?, address })
    };
    Ok(events.iter().filter_map(read).collect())
}

/// When an event was written.
pub fn event_time(xml: &str) -> Option<OffsetDateTime> {
    let rest = &xml[xml.find("<TimeCreated")?..];
    let rest = &rest[rest.find("SystemTime=")? + "SystemTime=".len()..];
    let quote = rest.chars().next()?;
    let text = rest[1..].split(quote).next()?;
    OffsetDateTime::parse(text, &Rfc3339).ok()
}

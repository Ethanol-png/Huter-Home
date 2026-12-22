//! Protections inside Windows that make a break-in harder.

use std::time::SystemTime;

use hu_core::TextRef;
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe, Value};

use crate::Seen;
use crate::updates::windows_build;

pub(crate) fn memory_integrity(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const SETTING: &str =
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
    if probe.memory_integrity_running()? {
        return Ok(Seen::good("checkup.memory-integrity.on"));
    }
    // Switched on but not running: it needs a restart, or a driver blocks it.
    Ok(if probe.number(Hive::LocalMachine, SETTING, "Enabled")? == Some(1) {
        Seen::attention("checkup.memory-integrity.not-running")
    } else {
        Seen::attention("checkup.memory-integrity.off")
    })
}

pub(crate) fn driver_blocklist(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const CONFIG: &str = r"SYSTEM\CurrentControlSet\Control\CI\Config";
    /// Windows 11 22H2, the first with the list on for everyone.
    const ON_BY_DEFAULT: u32 = 22_621;
    let on = match probe.number(Hive::LocalMachine, CONFIG, "VulnerableDriverBlocklistEnable")? {
        Some(value) => value != 0,
        // Memory integrity brings the list with it.
        None => windows_build(probe)? >= ON_BY_DEFAULT || probe.memory_integrity_running()?,
    };
    Ok(if on {
        Seen::good("checkup.driver-blocklist.on")
    } else {
        Seen::attention("checkup.driver-blocklist.off")
    })
}

/// Windows has these on unless someone switched them off for the whole PC.
pub(crate) fn exploit_protection(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const KERNEL: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel";
    const MEMORY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
    /// Each protection has four bits, and 2 means "always off". The positions
    /// are those of the `PROCESS_CREATION_MITIGATION_POLICY_*` constants.
    const ALWAYS_OFF: u64 = 2;
    const PROTECTIONS: &[(u32, &str)] = &[
        (16, "Random memory layout"),
        (20, "Random memory layout (64-bit)"),
        (40, "Control flow guard"),
    ];

    let options = match probe.value(Hive::LocalMachine, KERNEL, "MitigationOptions")? {
        Some(Value::Number(number)) => number as u64,
        Some(Value::Bytes(bytes)) => {
            let mut first = [0; 8];
            let length = bytes.len().min(8);
            first[..length].copy_from_slice(&bytes[..length]);
            u64::from_le_bytes(first)
        }
        _ => 0,
    };
    let mut off: Vec<&str> = PROTECTIONS
        .iter()
        .filter(|(shift, _)| (options >> shift) & 0xf == ALWAYS_OFF)
        .map(|(_, name)| *name)
        .collect();
    if !probe.dep_enabled()? {
        off.push("Data execution prevention");
    }
    if probe.number(Hive::LocalMachine, MEMORY, "MoveImages")? == Some(0) {
        off.push("Random program layout");
    }
    if off.is_empty() {
        return Ok(Seen::good("checkup.exploit-protection.on"));
    }
    let text = TextRef::new("checkup.exploit-protection.off").with("count", off.len().to_string());
    Ok(off.iter().fold(Seen::attention(text), |seen, name| seen.because(*name, "Off")))
}

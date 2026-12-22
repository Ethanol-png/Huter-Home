//! Ways into this PC from the network.

use std::time::SystemTime;

use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};

use crate::Seen;

pub(crate) fn remote_desktop(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services";
    const SERVER: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
    const CONNECTION: &str =
        r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
    // A policy wins over the setting.
    let read = |key, name| match probe.number(Hive::LocalMachine, POLICY, name)? {
        Some(value) => Ok(Some(value)),
        None => probe.number(Hive::LocalMachine, key, name),
    };
    if read(SERVER, "fDenyTSConnections")? != Some(0) {
        return Ok(Seen::good("checkup.remote-desktop.off"));
    }
    // Without this, anyone who reaches the PC sees its sign-in screen.
    Ok(if read(CONNECTION, "UserAuthentication")? == Some(1) {
        Seen::attention("checkup.remote-desktop.on")
    } else {
        Seen::urgent("checkup.remote-desktop.weak")
    })
}

/// The first version of Windows file sharing, which WannaCry spread through.
pub(crate) fn smb1(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const DRIVER: &str = r"SYSTEM\CurrentControlSet\Services\mrxsmb10";
    const ENABLED: i64 = 1;
    let feature = probe
        .query(
            r"ROOT\CIMV2",
            "SELECT InstallState FROM Win32_OptionalFeature WHERE Name = 'SMB1Protocol'",
        )?
        .first()
        .and_then(|row| row.number("InstallState"));
    let on = match feature {
        Some(state) => state == ENABLED,
        // Windows Server has another name for it, but the same driver.
        None => {
            probe.values(Hive::LocalMachine, DRIVER)?.is_some()
                && probe.number(Hive::LocalMachine, DRIVER, "Start")? != Some(4)
        }
    };
    Ok(if on { Seen::attention("checkup.smb1.on") } else { Seen::good("checkup.smb1.off") })
}

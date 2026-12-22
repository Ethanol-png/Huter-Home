//! Starting safely, and what a thief could read.

use std::time::SystemTime;

use hu_sysinfo::probe::{DriveEncryption, Read, Tpm};
use hu_sysinfo::{Hive, Probe, ReadError};

use crate::Seen;

const SECURE_BOOT: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot";

fn secure_boot_state(probe: &dyn Probe) -> Read<Option<bool>> {
    let key = format!(r"{SECURE_BOOT}\State");
    let state = probe.number(Hive::LocalMachine, &key, "UEFISecureBootEnabled")?;
    Ok(state.map(|state| state != 0))
}

pub(crate) fn secure_boot(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    Ok(match secure_boot_state(probe)? {
        Some(true) => Seen::good("checkup.secure-boot.on"),
        Some(false) => Seen::attention("checkup.secure-boot.off"),
        // Windows only has this value if the PC started the modern way.
        None => Seen::info("checkup.secure-boot.old-start"),
    })
}

/// Microsoft's 2011 certificates ran out in 2026. PCs without the 2023 ones
/// still start, but get no new protection for the start itself.
/// <https://support.microsoft.com/kb/5079373>
pub(crate) fn certificates(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    if secure_boot_state(probe)? != Some(true) {
        return Ok(Seen::info("checkup.secure-boot-certificates.not-used"));
    }
    let key = format!(r"{SECURE_BOOT}\Servicing");
    Ok(match probe.text(Hive::LocalMachine, &key, "UEFICA2023Status")?.as_deref() {
        Some("Updated") => Seen::good("checkup.secure-boot-certificates.new"),
        Some(state) => Seen::attention("checkup.secure-boot-certificates.old")
            .because("State", state.to_owned()),
        // Windows writes this only once the update has reached the PC.
        None => Seen::info("checkup.secure-boot-certificates.unclear"),
    })
}

pub(crate) fn tpm(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    Ok(match probe.tpm()? {
        Some(Tpm::V2) => Seen::good("checkup.tpm.v2"),
        Some(Tpm::V1) => Seen::info("checkup.tpm.v1"),
        None => Seen::info("checkup.tpm.none"),
    })
}

pub(crate) fn drive_encryption(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let drive = probe
        .text(Hive::LocalMachine, VERSION, "SystemRoot")?
        .and_then(|folder| folder.chars().next())
        .filter(char::is_ascii_alphabetic)
        .ok_or_else(|| ReadError::Failed("Windows didn't say which drive it is on".into()))?;
    let state = probe.drive_encryption(drive.to_ascii_uppercase())?;
    let seen = match state {
        DriveEncryption::On => Seen::good("checkup.drive-encryption.on"),
        DriveEncryption::Encrypting => Seen::info("checkup.drive-encryption.working"),
        DriveEncryption::Off | DriveEncryption::Decrypting => {
            Seen::attention("checkup.drive-encryption.off")
        }
        DriveEncryption::Suspended => Seen::attention("checkup.drive-encryption.suspended"),
        // The drive is scrambled but its key lies next to it, unprotected.
        DriveEncryption::WaitingForActivation => {
            Seen::attention("checkup.drive-encryption.waiting")
        }
        DriveEncryption::NotEncryptable => Seen::info("checkup.drive-encryption.not-possible"),
        // Windows runs from this drive, so it can't be locked.
        DriveEncryption::Locked => {
            return Err(ReadError::Failed("the Windows drive says it's locked".into()));
        }
    };
    Ok(seen.because("Drive", format!("{drive}:")))
}

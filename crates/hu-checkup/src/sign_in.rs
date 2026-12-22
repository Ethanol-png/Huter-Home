use std::time::SystemTime;

use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};

use crate::Seen;

/// "Do you want to allow this app to make changes?"
pub(crate) fn uac(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
    let is_zero = |name| Ok(probe.number(Hive::LocalMachine, POLICY, name)? == Some(0));
    Ok(if is_zero("EnableLUA")? {
        Seen::urgent("checkup.uac.off")
    } else if is_zero("ConsentPromptBehaviorAdmin")? {
        Seen::urgent("checkup.uac.silent")
    } else if is_zero("PromptOnSecureDesktop")? {
        Seen::attention("checkup.uac.weak")
    } else {
        Seen::good("checkup.uac.on")
    })
}

/// What happens when a USB stick or a disc goes in.
pub(crate) fn autoplay(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const HANDLERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
    const POLICY: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    /// One bit for each kind of drive. All eight mean "never".
    const EVERY_DRIVE: u32 = 0xff;
    let mut off = probe.number(Hive::CurrentUser, HANDLERS, "DisableAutoplay")? == Some(1);
    for hive in [Hive::LocalMachine, Hive::CurrentUser] {
        let drives = probe.number(hive, POLICY, "NoDriveTypeAutoRun")?.unwrap_or_default();
        off |= drives & EVERY_DRIVE == EVERY_DRIVE;
    }
    Ok(if off {
        Seen::good("checkup.autoplay.off")
    } else {
        // Windows asks before it starts anything from a stick, so this is a
        // preference and not a hole.
        Seen::info("checkup.autoplay.on")
    })
}

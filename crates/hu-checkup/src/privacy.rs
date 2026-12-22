use std::time::SystemTime;

use hu_core::TextRef;
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};

use crate::{Seen, permissions};

pub(crate) fn advertising_id(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const SETTING: &str = r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo";
    let off = probe.number(Hive::LocalMachine, POLICY, "DisabledByGroupPolicy")? == Some(1)
        || probe.number(Hive::CurrentUser, SETTING, "Enabled")? == Some(0);
    Ok(if off {
        Seen::good("checkup.advertising-id.off")
    } else {
        Seen::attention("checkup.advertising-id.on")
    })
}

pub(crate) fn diagnostic_data(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
    const SETTING: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";
    const NAME: &str = "AllowTelemetry";
    let level = match probe.number(Hive::LocalMachine, POLICY, NAME)? {
        Some(level) => Some(level),
        None => probe.number(Hive::LocalMachine, SETTING, NAME)?,
    };
    Ok(match level {
        // 0 is "off", which only some editions follow, and 1 "required only".
        Some(0 | 1) => Seen::good("checkup.diagnostic-data.required"),
        Some(_) => Seen::attention("checkup.diagnostic-data.optional"),
        None => Seen::info("checkup.diagnostic-data.not-set"),
    })
}

pub(crate) fn clipboard_sync(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const SETTING: &str = r"Software\Microsoft\Clipboard";
    let on = probe.number(Hive::CurrentUser, SETTING, "EnableCloudClipboard")? == Some(1);
    Ok(if on {
        Seen::attention("checkup.clipboard-sync.on")
    } else {
        Seen::good("checkup.clipboard-sync.off")
    })
}

/// How many apps may use the camera, the microphone and the location. Which
/// ones are right is up to the person, so this only tells.
pub(crate) fn app_permissions(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let mut text = TextRef::new("checkup.app-permissions.count");
    let mut evidence = Vec::new();
    for name in ["camera", "microphone", "location"] {
        let apps = permissions::allowed_apps(probe, name)?;
        text = text.with(name, apps.len().to_string());
        if !apps.is_empty() {
            evidence.push((name, apps.join(", ")));
        }
    }
    let mut seen = Seen::info(text);
    // App names say something about the person, so reports leave them out.
    seen.evidence
        .extend(evidence.into_iter().map(|(name, apps)| hu_core::Evidence::private(name, apps)));
    Ok(seen)
}

/// Windows says what was chosen only when a policy turned the history off, so
/// this never claims that it is on.
pub(crate) fn activity_history(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
    let off = probe.number(Hive::LocalMachine, POLICY, "EnableActivityFeed")? == Some(0)
        || probe.number(Hive::LocalMachine, POLICY, "PublishUserActivities")? == Some(0);
    Ok(if off {
        Seen::good("checkup.activity-history.off")
    } else {
        Seen::info("checkup.activity-history.not-set")
    })
}

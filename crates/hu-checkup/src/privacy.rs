use std::time::SystemTime;

use hu_core::TextRef;
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};

use crate::Seen;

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

const CONSENT: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

/// How many apps may use the camera, the microphone and the location. Which
/// ones are right is up to the person, so this only tells.
pub(crate) fn app_permissions(probe: &dyn Probe, _: SystemTime) -> Read<Seen> {
    let mut text = TextRef::new("checkup.app-permissions.count");
    let mut evidence = Vec::new();
    for (windows_name, name) in
        [("webcam", "camera"), ("microphone", "microphone"), ("location", "location")]
    {
        let apps = allowed_apps(probe, windows_name)?;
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

fn allowed_apps(probe: &dyn Probe, capability: &str) -> Read<Vec<String>> {
    let store = format!(r"{CONSENT}\{capability}");
    let is_allowed = |key: &str| -> Read<bool> {
        Ok(probe.text(Hive::CurrentUser, key, "Value")?.as_deref() == Some("Allow"))
    };
    // The switch for everything comes first.
    if !is_allowed(&store)? {
        return Ok(Vec::new());
    }
    let mut apps = Vec::new();
    // Desktop apps share one switch and are listed once they've used it.
    let desktop = format!(r"{store}\NonPackaged");
    for (parent, is_desktop) in [(&store, false), (&desktop, true)] {
        if is_desktop && !is_allowed(parent)? {
            continue;
        }
        for app in probe.subkeys(Hive::CurrentUser, parent)?.unwrap_or_default() {
            if app.eq_ignore_ascii_case("NonPackaged") {
                continue;
            }
            if is_desktop || is_allowed(&format!(r"{parent}\{app}"))? {
                apps.push(short_name(&app));
            }
        }
    }
    apps.sort();
    apps.dedup();
    Ok(apps)
}

/// `C:#Program Files#App#app.exe` becomes `app.exe`, and
/// `Microsoft.WindowsCamera_8wekyb3d8bbwe` becomes `Microsoft.WindowsCamera`.
fn short_name(app: &str) -> String {
    match app.rsplit_once('#') {
        Some((_, file)) => file.to_owned(),
        None => app.split('_').next().unwrap_or(app).to_owned(),
    }
}

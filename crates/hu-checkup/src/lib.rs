//! Hüter's security and privacy checks.
//!
//! Each check reads a few settings through [`hu_sysinfo::Probe`], which can't
//! change anything, and says what it saw as a [`Finding`]. If a setting can't be
//! read the finding is [`Status::Unknown`]: `?` on any read does that.

mod antivirus;
mod boot;
mod browsers;
mod firewall;
mod hardening;
mod permissions;
mod privacy;
mod remote;
mod settings_page;
mod sign_in;
mod updates;

use std::sync::Arc;
use std::time::SystemTime;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use hu_sysinfo::Probe;
use hu_sysinfo::probe::Read;

pub use browsers::Browsers;
pub use permissions::{Allowed, AppUse, Permission, Switch, overview as app_permissions};
pub use settings_page::settings_page;

/// What a check saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seen {
    status: Status,
    text: TextRef,
    evidence: Vec<Evidence>,
}

impl Seen {
    fn new(status: Status, text: impl Into<TextRef>) -> Self {
        Self { status, text: text.into(), evidence: Vec::new() }
    }

    fn good(text: impl Into<TextRef>) -> Self {
        Self::new(Status::Good, text)
    }

    fn info(text: impl Into<TextRef>) -> Self {
        Self::new(Status::Info, text)
    }

    fn attention(text: impl Into<TextRef>) -> Self {
        Self::new(Status::Attention, text)
    }

    fn urgent(text: impl Into<TextRef>) -> Self {
        Self::new(Status::Urgent, text)
    }

    #[must_use]
    fn because(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.evidence.push(Evidence::new(label, value));
        self
    }
}

type Look = fn(&dyn Probe, SystemTime) -> Read<Seen>;

struct PcCheck {
    id: &'static str,
    module: Module,
    area: Area,
    look: Look,
    probe: Arc<dyn Probe>,
}

impl Check for PcCheck {
    fn id(&self) -> &str {
        self.id
    }

    fn module(&self) -> Module {
        self.module
    }

    fn area(&self) -> Area {
        self.area
    }

    fn run(&self) -> Finding {
        finding(self, (self.look)(&*self.probe, SystemTime::now()))
    }
}

/// Turns what was seen into a finding. A failed read becomes "unknown", with
/// the check's own words for that.
pub(crate) fn finding(check: &dyn Check, seen: Read<Seen>) -> Finding {
    let seen = seen.unwrap_or_else(|error| {
        Seen::new(Status::Unknown, TextRef::new(format!("{}.unknown", check.id())))
            .because("Reason", error.to_string())
    });
    let start = Finding::new(check.id(), check.module(), check.area(), seen.status, seen.text);
    seen.evidence.into_iter().fold(start, Finding::with_evidence)
}

/// Every check in this crate, in the order the app lists them.
const CHECKS: &[(&str, Module, Area, Look)] = {
    use Area::{Privacy as PrivacyArea, Protection, Updates};
    use Module::{Privacy, Protect};
    &[
        ("checkup.antivirus", Protect, Protection, antivirus::antivirus),
        ("checkup.firewall", Protect, Protection, firewall::firewall),
        ("checkup.windows-update", Protect, Updates, updates::automatic),
        ("checkup.drive-encryption", Protect, Protection, boot::drive_encryption),
        ("checkup.virus-definitions", Protect, Updates, antivirus::definitions),
        ("checkup.windows-version", Protect, Updates, updates::version),
        ("checkup.smartscreen", Protect, Protection, firewall::smartscreen),
        ("checkup.tamper-protection", Protect, Protection, antivirus::tamper_protection),
        ("checkup.unwanted-apps", Protect, Protection, antivirus::unwanted_apps),
        ("checkup.cloud-protection", Protect, Protection, antivirus::cloud_protection),
        ("checkup.ransomware-shield", Protect, Protection, antivirus::ransomware_shield),
        ("checkup.network-protection", Protect, Protection, antivirus::network_protection),
        ("checkup.memory-integrity", Protect, Protection, hardening::memory_integrity),
        ("checkup.driver-blocklist", Protect, Protection, hardening::driver_blocklist),
        ("checkup.exploit-protection", Protect, Protection, hardening::exploit_protection),
        ("checkup.secure-boot", Protect, Protection, boot::secure_boot),
        ("checkup.secure-boot-certificates", Protect, Updates, boot::certificates),
        ("checkup.tpm", Protect, Protection, boot::tpm),
        ("checkup.uac", Protect, Protection, sign_in::uac),
        ("checkup.remote-desktop", Protect, Protection, remote::remote_desktop),
        ("checkup.smb1", Protect, Protection, remote::smb1),
        ("checkup.autoplay", Protect, Protection, sign_in::autoplay),
        ("checkup.advertising-id", Privacy, PrivacyArea, privacy::advertising_id),
        ("checkup.diagnostic-data", Privacy, PrivacyArea, privacy::diagnostic_data),
        ("checkup.clipboard-sync", Privacy, PrivacyArea, privacy::clipboard_sync),
        ("checkup.activity-history", Privacy, PrivacyArea, privacy::activity_history),
        ("checkup.app-permissions", Privacy, PrivacyArea, privacy::app_permissions),
    ]
};

/// All checks for one PC. `browsers` is `None` if the user's folders aren't
/// known, and the browser check is then left out.
pub fn checks(probe: &Arc<dyn Probe>, browsers: Option<Browsers>) -> Vec<Box<dyn Check>> {
    let mut checks: Vec<Box<dyn Check>> = CHECKS
        .iter()
        .map(|&(id, module, area, look)| -> Box<dyn Check> {
            Box::new(PcCheck { id, module, area, look, probe: Arc::clone(probe) })
        })
        .collect();
    if let Some(browsers) = browsers {
        checks.push(Box::new(browsers::BrowserCheck { browsers, probe: Arc::clone(probe) }));
    }
    checks
}

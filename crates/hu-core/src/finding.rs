use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{Area, Fix, Module, SCHEMA_VERSION, TextRef};

/// What a check concluded.
///
/// The order is from least to most pressing, so `max()` gives the status to
/// show for a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum Status {
    /// Checked, and fine.
    Good,
    /// Worth knowing. Nothing to do, and no effect on the score.
    Info,
    /// The check couldn't tell, for example because a setting couldn't be
    /// read. Never shown as good and never counted in the score.
    Unknown,
    /// Should be fixed when convenient.
    Attention,
    /// Needs the person now. Caps the overall score.
    Urgent,
}

impl Status {
    /// Whether the check reached a conclusion that can count towards the score.
    pub const fn is_known(self) -> bool {
        !matches!(self, Status::Unknown)
    }

    pub const fn needs_action(self) -> bool {
        matches!(self, Status::Attention | Status::Urgent)
    }
}

/// One fact behind a finding, shown when the person opens it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Evidence {
    pub label: String,
    pub value: String,
    /// True for anything that could identify the person or their files, such
    /// as a path, a device name or an address. Support reports leave it out.
    #[serde(default)]
    pub private: bool,
}

impl Evidence {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self { label: label.into(), value: value.into(), private: false }
    }

    pub fn private(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self { label: label.into(), value: value.into(), private: true }
    }
}

/// The result of one check. Good results are findings too, so the app can list
/// everything it looked at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Finding {
    pub schema: u32,
    /// Stable name of the check, such as `checkup.firewall`. It stays the same
    /// whatever the check concludes.
    pub id: String,
    pub module: Module,
    pub area: Area,
    pub status: Status,
    /// Which words to show. See [`crate::Catalog`].
    pub text: TextRef,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    /// The change Hüter offers, if there is a safe one.
    #[serde(default)]
    pub fix: Option<Fix>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", schemars(with = "String"), ts(type = "string"))]
    pub found_at: OffsetDateTime,
}

impl Finding {
    pub fn new(
        id: impl Into<String>,
        module: Module,
        area: Area,
        status: Status,
        text: impl Into<TextRef>,
    ) -> Self {
        Self {
            schema: SCHEMA_VERSION,
            id: id.into(),
            module,
            area,
            status,
            text: text.into(),
            evidence: Vec::new(),
            fix: None,
            found_at: OffsetDateTime::now_utc(),
        }
    }

    #[must_use]
    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence.push(evidence);
        self
    }

    #[must_use]
    pub fn with_fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);
        self
    }

    /// A copy that is safe to put in a support report.
    #[must_use]
    pub fn redacted(&self) -> Self {
        let mut copy = self.clone();
        for item in copy.evidence.iter_mut().filter(|e| e.private) {
            item.value = "(left out)".to_owned();
        }
        // Parameters end up inside sentences and aren't marked one by one, so
        // none of them are kept.
        for value in copy.text.params.values_mut() {
            *value = "(left out)".to_owned();
        }
        copy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_orders_by_urgency() {
        assert!(Status::Urgent > Status::Attention);
        assert!(Status::Attention > Status::Unknown);
        assert!(Status::Unknown > Status::Good);
    }

    #[test]
    fn json_round_trip_keeps_everything() {
        let finding = Finding::new(
            "checkup.firewall",
            Module::Protect,
            Area::Protection,
            Status::Attention,
            TextRef::new("checkup.firewall.off").with("profile", "Public"),
        )
        .with_evidence(Evidence::new("Profile", "Public"));
        let json = serde_json::to_string(&finding).unwrap();
        assert_eq!(serde_json::from_str::<Finding>(&json).unwrap(), finding);
        assert!(json.contains(r#""status":"attention""#));
    }

    #[test]
    fn redacting_removes_private_values_only() {
        let finding = Finding::new(
            "secrets.file",
            Module::Privacy,
            Area::Privacy,
            Status::Attention,
            TextRef::new("secrets.file.found").with("path", r"C:\Users\sam\seed.txt"),
        )
        .with_evidence(Evidence::private("File", r"C:\Users\sam\seed.txt"))
        .with_evidence(Evidence::new("Size", "1 KB"));
        let json = serde_json::to_string(&finding.redacted()).unwrap();
        assert!(!json.contains("sam"));
        assert!(json.contains("1 KB"));
    }
}

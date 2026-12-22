//! What a scan says.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Hits by one rule in a single scan before it counts as a likely mistake.
pub const BRAKE: usize = 20;

/// Which part of Hüter recognised a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub enum Engine {
    /// The file is byte for byte a known one.
    Fingerprint,
    /// The file has the marks of a known family.
    Rules,
    /// ClamAV, if the person installed it.
    ClamAv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "ThreatKind"))]
pub enum Kind {
    /// A harmless file made for testing antivirus programs.
    Test,
    /// Adware and other programs people rarely want.
    Unwanted,
    Malware,
}

/// One engine's reason for flagging a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct Detection {
    pub engine: Engine,
    pub kind: Kind,
    /// The rule's own name, such as `Win32_Ransomware_Example`.
    pub rule: String,
    /// Who wrote the rule. Some rule licences ask for this to be shown.
    #[serde(default)]
    pub author: Option<String>,
}

/// A file that at least one engine flagged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct Found {
    /// Names this file in this report. Screens send it back instead of a path.
    pub id: u32,
    #[serde(serialize_with = "readable")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub path: PathBuf,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub bytes: u64,
    /// Lower-case hex. Quarantine takes the file only if it still matches.
    pub sha256: String,
    pub detections: Vec<Detection>,
    /// Every rule that flagged this file also flagged so many others that a
    /// faulty rule is more likely than an infection.
    pub probably_mistaken: bool,
}

impl Found {
    pub fn kind(&self) -> Kind {
        self.detections.iter().map(|d| d.kind).max().unwrap_or(Kind::Malware)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "NotCheckedReason"))]
pub enum Why {
    /// Windows doesn't let this account read it.
    NoAccess,
    /// Another program keeps it locked.
    InUse,
    /// It is only in the cloud. Reading it would download it.
    CloudOnly,
    /// It made the scanner crash.
    BrokeTheScanner,
    TookTooLong,
    /// Its fingerprint was compared, but it is too large for the rules.
    TooLarge,
    ReadError,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/"))]
pub struct NotChecked {
    #[serde(serialize_with = "readable")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub path: PathBuf,
    pub why: Why,
}

/// The result of one scan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "ScanReport"))]
pub struct Report {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub started: OffsetDateTime,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub seconds: u64,
    /// Files that every engine in `engines` looked at.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub checked: u64,
    pub found: Vec<Found>,
    /// The first files that couldn't be checked fully; `not_checked_total`
    /// counts all of them.
    pub not_checked: Vec<NotChecked>,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub not_checked_total: u64,
    /// The person pressed Stop.
    pub stopped: bool,
    pub engines: Vec<Engine>,
    /// Version of the threat data that was used.
    pub rules_version: String,
}

/// Marks files that were only flagged by rules that hit too much.
pub fn apply_brake(found: &mut [Found]) {
    let mut hits = std::collections::HashMap::<(Engine, &str), usize>::new();
    for detection in found.iter().flat_map(|f| &f.detections) {
        // A fingerprint can't be too broad: copies of one file are one file.
        if detection.engine != Engine::Fingerprint && detection.kind != Kind::Test {
            *hits.entry((detection.engine, &detection.rule)).or_default() += 1;
        }
    }
    let braked: Vec<bool> = found
        .iter()
        .map(|file| {
            file.detections
                .iter()
                .all(|d| hits.get(&(d.engine, d.rule.as_str())).is_some_and(|n| *n >= BRAKE))
        })
        .collect();
    for (file, braked) in found.iter_mut().zip(braked) {
        file.probably_mistaken = braked;
    }
}

fn readable<S: serde::Serializer>(path: &std::path::Path, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&path_text(path))
}

/// The path as people know it: no `\\?\` prefix.
pub fn path_text(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: u32, rules: &[(&str, Engine)]) -> Found {
        Found {
            id,
            path: format!("{id}").into(),
            bytes: 1,
            sha256: String::new(),
            detections: rules
                .iter()
                .map(|(rule, engine)| Detection {
                    engine: *engine,
                    kind: Kind::Malware,
                    rule: (*rule).to_owned(),
                    author: None,
                })
                .collect(),
            probably_mistaken: false,
        }
    }

    #[test]
    fn a_rule_that_hits_twenty_files_is_doubted() {
        let mut files: Vec<_> = (0..20).map(|i| found(i, &[("broad", Engine::Rules)])).collect();
        apply_brake(&mut files[..19]);
        assert!(files.iter().all(|f| !f.probably_mistaken));
        files.push(found(20, &[("broad", Engine::Rules), ("exact", Engine::Rules)]));
        apply_brake(&mut files);
        assert!(files[..20].iter().all(|f| f.probably_mistaken));
        assert!(!files[20].probably_mistaken, "another rule also flagged this one");
    }

    #[test]
    fn copies_of_a_known_file_are_never_doubted() {
        let mut files: Vec<_> =
            (0..30).map(|i| found(i, &[("known", Engine::Fingerprint)])).collect();
        apply_brake(&mut files);
        assert!(files.iter().all(|f| !f.probably_mistaken));
    }
}

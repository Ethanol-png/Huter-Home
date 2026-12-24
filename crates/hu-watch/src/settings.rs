//! Says when a protection that was on has been switched off. It only reads the
//! results of the checks, and never switches anything back.

use std::collections::BTreeMap;

use hu_core::{Finding, Status, TextRef, UndoRecord, UndoState};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::{Event, Level, Watcher};

/// How often to look at the protections.
const EVERY: Duration = Duration::hours(1);
/// A change has to be seen twice, at least this far apart.
const CONFIRM: Duration = Duration::minutes(1);

/// The checks that are watched, and the protection each is about. The names are
/// put into "{setting} was on and is now off", so each names something that is
/// good while on.
pub const WATCHED: [(&str, &str); 14] = [
    ("checkup.antivirus", "Real-time antivirus"),
    ("checkup.tamper-protection", "Tamper protection"),
    ("checkup.cloud-protection", "Cloud protection"),
    ("checkup.network-protection", "Network protection"),
    ("checkup.ransomware-shield", "The ransomware shield"),
    ("checkup.unwanted-apps", "Unwanted app blocking"),
    ("checkup.firewall", "The firewall"),
    ("checkup.smartscreen", "SmartScreen"),
    ("checkup.uac", "The full permission prompt"),
    ("checkup.smb1", "The block on old file sharing"),
    ("checkup.remote-desktop", "The block on Remote Desktop"),
    ("checkup.driver-blocklist", "The vulnerable driver blocklist"),
    ("checkup.memory-integrity", "Memory integrity"),
    ("checkup.secure-boot", "Secure Boot"),
];

/// The watched checks whose "off" is only worth knowing.
const OPTIONAL: [&str; 2] = ["checkup.network-protection", "checkup.ransomware-shield"];

/// Whether the check with this id is one of the watched ones.
pub fn is_watched(id: &str) -> bool {
    WATCHED.iter().any(|(watched, _)| *watched == id)
}

/// What the protections were at the last look that could tell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Baseline {
    /// The version of Hüter that saw them. Another one may judge differently.
    version: String,
    seen: BTreeMap<String, Remembered>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Remembered {
    status: Status,
    /// Seconds since 1970.
    at: i64,
}

impl Watcher {
    /// Whether it is time to run the watched checks again.
    pub fn settings_due(&self, now: OffsetDateTime) -> bool {
        self.settings_unconfirmed()
            || self
                .settings_looked
                .is_none_or(|last| !(Duration::ZERO..EVERY).contains(&(now - last)))
    }

    /// Whether something looked switched off and waits for a second look. Only
    /// then is the history of changes needed.
    pub fn settings_unconfirmed(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Forgets what the protections were. The next look is a silent one.
    pub fn forget_settings(&mut self) {
        self.memory.settings = None;
        self.pending.clear();
        self.settings_looked = None;
    }

    /// What has been switched off since it was last seen on. `history` is what
    /// Hüter changed: a change the person took back there is their own choice.
    pub fn settings(
        &mut self,
        findings: &[Finding],
        history: &[UndoRecord],
        version: &str,
        now: OffsetDateTime,
    ) -> Vec<Event> {
        self.settings_looked = Some(now);
        let mut pending = std::mem::take(&mut self.pending);
        let baseline = self.memory.settings.get_or_insert_default();
        if baseline.version != version {
            *baseline = Baseline { version: version.to_owned(), seen: BTreeMap::new() };
            pending.clear();
        }
        let mut news = Vec::new();
        for finding in findings {
            let Some((id, name)) = WATCHED.iter().find(|(id, _)| *id == finding.id) else {
                continue;
            };
            // Neither news nor something to remember.
            if finding.status == Status::Unknown {
                continue;
            }
            let remember = Remembered { status: finding.status, at: now.unix_timestamp() };
            let was = baseline.seen.get(*id).copied();
            // An antivirus that needs an update has not been switched off.
            // For the score, some checks call "off" only worth knowing. Having
            // been switched off is still news. An antivirus that needs an update
            // has not been switched off.
            let off = (finding.status != Status::Good
                && OPTIONAL.contains(id)
                && finding.text.id.strip_prefix(id) == Some(".off"))
                || (finding.status.needs_action()
                    && finding.text.id != "checkup.antivirus.other-old");
            if let Some(was) = was.filter(|was| off && was.status == Status::Good) {
                let first = pending.get(*id).copied().unwrap_or(now);
                if now - first < CONFIRM {
                    self.pending.insert((*id).to_owned(), first);
                    continue;
                }
                if !taken_back(history, id, was.at) {
                    let level = if finding.status == Status::Urgent {
                        Level::Urgent
                    } else {
                        Level::Notice
                    };
                    let text = TextRef::new("watch.setting.changed").with("setting", *name);
                    news.push((format!("setting:{id}"), level, text));
                }
            }
            baseline.seen.insert((*id).to_owned(), remember);
        }
        news.sort_by_key(|(_, level, _)| std::cmp::Reverse(*level));
        news.into_iter()
            .filter_map(|(about, level, text)| self.event(about, level, text, now))
            .collect()
    }
}

/// Whether the person took back, in Hüter, a change for this check since it was
/// last seen on.
fn taken_back(history: &[UndoRecord], check: &str, seen_on: i64) -> bool {
    history.iter().any(|record| {
        // Some screens name the check, others what it found.
        let about_it = record
            .finding_id
            .strip_prefix(check)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
        about_it
            && matches!(record.undo, UndoState::Undone { at } if at.unix_timestamp() >= seen_on)
    })
}

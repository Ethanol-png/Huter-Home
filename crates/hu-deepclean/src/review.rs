//! What the scan recommends, and what the person ticked.

use std::collections::BTreeSet;

use hu_cleaner::BatchId;
use hu_core::{Fix, TextRef};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The steps, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepStep"))]
pub enum StepId {
    /// First, so that Windows' settings can be taken back to before the rest.
    RestorePoint,
    /// A quick look for malware, before anything else is moved or deleted.
    Threats,
    /// What the checks found that Hüter can put right. Settings come before
    /// anything is deleted.
    Fixes,
    Startup,
    Junk,
    BrowserData,
    RecycleBin,
    /// Folders of libraries that removed apps left behind.
    Leftovers,
    /// What Windows' own tools clear away, before anything new is installed.
    Windows,
    /// Windows' check of its own files, before anything new is installed: a
    /// pending restart would stop it, and a damaged file can stop an update.
    WindowsFiles,
    /// Updates for installed apps, after the space for them has been freed.
    Updates,
    /// Windows' own updates. They can need a restart, so nothing that writes
    /// much comes after them but the drives.
    WindowsUpdates,
    /// Drivers from Windows Update, after Windows itself is up to date.
    Drivers,
    /// Drive optimisation, once nothing more will be written or deleted.
    Drives,
    /// The checks, last: they describe how the PC is after the changes.
    Health,
}

impl StepId {
    pub const ALL: [Self; 15] = [
        Self::RestorePoint,
        Self::Threats,
        Self::Fixes,
        Self::Startup,
        Self::Junk,
        Self::BrowserData,
        Self::RecycleBin,
        Self::Leftovers,
        Self::Windows,
        Self::WindowsFiles,
        Self::Updates,
        Self::WindowsUpdates,
        Self::Drivers,
        Self::Drives,
        Self::Health,
    ];
}

/// One thing the person can tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepItem"))]
pub struct Item {
    /// The same from one scan to the next, such as `junk/user-temp`.
    pub key: String,
    pub step: StepId,
    /// Group, risk and undo, which decide whether it starts out ticked.
    pub fix: Fix,
    /// Which words to show.
    pub text: TextRef,
    pub browser: Option<hu_cleaner::browsers::Profile>,
    /// Files, apps or whatever is counted.
    pub count: u64,
    pub bytes: u64,
    /// Why it can't be ticked right now.
    pub blocked: Option<hu_cleaner::SkipReason>,
    /// The check whose Windows settings page helps, for what Hüter can't do.
    pub settings: Option<String>,
    /// Whether it starts out ticked, after what the person saved.
    pub ticked: bool,
    /// Files whose box differs from the item's, as the person saved them.
    pub differing: BTreeSet<u32>,
}

impl Item {
    pub fn new(key: impl Into<String>, step: StepId, fix: Fix, text: impl Into<TextRef>) -> Self {
        let ticked = fix.preselected();
        Self {
            key: key.into(),
            step,
            fix,
            text: text.into(),
            browser: None,
            count: 0,
            bytes: 0,
            blocked: None,
            settings: None,
            ticked,
            differing: BTreeSet::new(),
        }
    }

    /// A blocked item can't be ticked.
    pub fn blocked_by(mut self, reason: Option<hu_cleaner::SkipReason>) -> Self {
        self.ticked &= reason.is_none();
        self.blocked = reason;
        self
    }
}

/// What the person decided about one item.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepChoice"))]
pub struct Choice {
    pub key: String,
    pub ticked: bool,
    /// Files of the item whose box differs from the item's.
    #[serde(default)]
    pub differing: BTreeSet<u32>,
}

impl Choice {
    pub fn is_empty(&self) -> bool {
        !self.ticked && self.differing.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub at: OffsetDateTime,
    pub items: Vec<Item>,
    /// The person stopped the scan, or a step failed, so this isn't everything.
    pub incomplete: bool,
}

/// What one step did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub count: u64,
    pub bytes: u64,
    /// Files or items that were skipped, for example because they changed.
    pub left_alone: u64,
    /// Where moved files wait, so that they can all be brought back.
    pub batch: Option<BatchId>,
    /// Ids of the settings changes, for the same.
    pub changes: Vec<String>,
    /// What was ticked and didn't work.
    pub failed: Vec<Failed>,
    /// What was installed or repaired and needs a restart to finish.
    pub after_restart: Vec<TextRef>,
    /// What was found out along the way, for the report to say.
    pub notes: Vec<TextRef>,
}

/// One thing that was ticked and didn't work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// Which words name it.
    pub text: TextRef,
    /// Why, in words for the person.
    pub reason: String,
}

/// A review the person wants to come back to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub ticks: Vec<SavedTick>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTick {
    pub key: String,
    pub ticked: bool,
    /// Paths of the files whose box differed. Numbers would mean nothing after
    /// the next scan.
    pub apart: Vec<String>,
}

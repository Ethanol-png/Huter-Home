use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{SCHEMA_VERSION, TextRef};

/// How much could go wrong if a fix misbehaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum Risk {
    /// Only switches protection on, or removes something that is rebuilt.
    Low,
    /// Could change how an app behaves.
    Medium,
    /// Touches the person's own files, removes an app, or needs care.
    High,
}

/// The groups on the review screen, in the order they are listed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum ActionGroup {
    Updates,
    Downloads,
    Cleanup,
    Quarantine,
    Settings,
    Router,
    StartupAndApps,
    /// Things Hüter can't do for the person. There is nothing to apply.
    NeedsYou,
}

/// Whether a change can be taken back. The app says so before the click.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum UndoSupport {
    Full,
    /// Only for a while, such as the 7 days in the holding area.
    Limited,
    None,
}

/// What a fix needs before it can run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Needs {
    pub admin: bool,
    pub restart: bool,
    pub apps_closed: bool,
}

/// A change Hüter offers to make. It is only a description: nothing happens
/// until the person approves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Fix {
    /// Stable name of the action, such as `firewall.turn-on`.
    pub id: String,
    /// What the action needs to know, such as which app. Only the action itself
    /// understands it.
    #[serde(default)]
    pub params: serde_json::Value,
    pub group: ActionGroup,
    pub risk: Risk,
    pub undo: UndoSupport,
    #[serde(default)]
    pub needs: Needs,
    /// Bytes to download or free, when known.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub bytes: Option<u64>,
}

impl Fix {
    pub fn new(id: impl Into<String>, group: ActionGroup, risk: Risk, undo: UndoSupport) -> Self {
        Self {
            id: id.into(),
            params: serde_json::Value::Null,
            group,
            risk,
            undo,
            needs: Needs::default(),
            bytes: None,
        }
    }

    #[must_use]
    pub fn with(mut self, params: serde_json::Value) -> Self {
        self.params = params;
        self
    }

    #[must_use]
    pub fn needing(mut self, needs: Needs) -> Self {
        self.needs = needs;
        self
    }

    /// Whether the review screen may tick this for the person.
    ///
    /// Only low-risk updates, junk and protective settings are. Quarantine,
    /// router changes, start-up changes and uninstalls always need the
    /// person's own tick.
    pub fn preselected(&self) -> bool {
        self.risk == Risk::Low
            && matches!(
                self.group,
                ActionGroup::Updates | ActionGroup::Cleanup | ActionGroup::Settings
            )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum UndoState {
    Available,
    Undone {
        #[serde(with = "time::serde::rfc3339")]
        #[cfg_attr(feature = "bindings", schemars(with = "String"), ts(type = "string"))]
        at: OffsetDateTime,
    },
    /// The change can't be taken back, and why.
    NotPossible {
        reason: TextRef,
    },
}

/// What was changed, and what it was before. Written before the change is
/// made, so that a crash in the middle still leaves a way back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct UndoRecord {
    pub schema: u32,
    /// Unique for each change.
    pub id: String,
    pub fix_id: String,
    pub finding_id: String,
    /// What to show in the undo history.
    pub text: TextRef,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", schemars(with = "String"), ts(type = "string"))]
    pub applied_at: OffsetDateTime,
    /// When the way back goes away, such as the end of the holding period.
    #[serde(default, with = "time::serde::rfc3339::option")]
    #[cfg_attr(
        feature = "bindings",
        schemars(with = "Option<String>"),
        ts(type = "string | null")
    )]
    pub expires_at: Option<OffsetDateTime>,
    /// Whatever the fix needs to restore the old state. Only the crate that
    /// wrote it reads it.
    pub before: serde_json::Value,
    pub after: serde_json::Value,
    pub undo: UndoState,
}

impl UndoRecord {
    pub fn new(
        id: impl Into<String>,
        fix: &Fix,
        finding_id: impl Into<String>,
        text: impl Into<TextRef>,
        before: serde_json::Value,
        after: serde_json::Value,
    ) -> Self {
        Self {
            schema: SCHEMA_VERSION,
            id: id.into(),
            fix_id: fix.id.clone(),
            finding_id: finding_id.into(),
            text: text.into(),
            applied_at: OffsetDateTime::now_utc(),
            expires_at: None,
            before,
            after,
            undo: UndoState::Available,
        }
    }

    #[must_use]
    pub fn expiring_at(mut self, at: OffsetDateTime) -> Self {
        self.expires_at = Some(at);
        self
    }

    /// Whether the change can be taken back at the given time.
    pub fn can_undo(&self, now: OffsetDateTime) -> bool {
        self.undo == UndoState::Available && self.expires_at.is_none_or(|end| now < end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;

    #[test]
    fn risky_groups_are_never_ticked_for_the_person() {
        for group in [
            ActionGroup::Downloads,
            ActionGroup::Quarantine,
            ActionGroup::Router,
            ActionGroup::StartupAndApps,
            ActionGroup::NeedsYou,
        ] {
            assert!(!Fix::new("f", group, Risk::Low, UndoSupport::Full).preselected(), "{group:?}");
        }
        assert!(
            !Fix::new("f", ActionGroup::Cleanup, Risk::High, UndoSupport::Limited).preselected()
        );
        assert!(Fix::new("f", ActionGroup::Settings, Risk::Low, UndoSupport::Full).preselected());
    }

    #[test]
    fn undo_stops_at_the_end_of_the_holding_period_and_after_use() {
        let fix = Fix::new("clean.temp", ActionGroup::Cleanup, Risk::Low, UndoSupport::Limited);
        let now = OffsetDateTime::now_utc();
        let mut record = UndoRecord::new(
            "1",
            &fix,
            "cleaner.temp",
            "cleaner.temp.done",
            serde_json::Value::Null,
            serde_json::Value::Null,
        )
        .expiring_at(now + Duration::days(7));
        assert!(record.can_undo(now));
        assert!(!record.can_undo(now + Duration::days(7)));
        record.undo = UndoState::Undone { at: now };
        assert!(!record.can_undo(now));
    }
}

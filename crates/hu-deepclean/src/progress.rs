//! What the progress screen shows.

use serde::{Deserialize, Serialize};

use crate::StepId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepPaused"))]
pub enum Paused {
    /// The person pressed Pause.
    Asked,
    /// A game, a film or a presentation fills the screen.
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepState"))]
pub enum State {
    Waiting,
    Running,
    Done,
    /// Skipped by the person, or because nothing of the step was ticked.
    Skipped,
    Failed {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepRow"))]
pub struct Row {
    pub step: StepId,
    pub state: State,
    pub done: u64,
    /// `None` while unknown, so the screen shows a moving bar.
    pub total: Option<u64>,
    /// `None` once finished.
    pub seconds_left: Option<u64>,
    /// What the step found or did.
    pub count: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "deep/", rename = "DeepProgress"))]
pub struct Progress {
    pub rows: Vec<Row>,
    pub seconds_left: u64,
    pub paused: Option<Paused>,
}

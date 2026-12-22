use serde::{Deserialize, Serialize};

use crate::{Catalog, Finding, Overview, PlainWords};

/// A finding together with its words, ready for a screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct FindingView {
    #[serde(flatten)]
    pub finding: Finding,
    pub words: PlainWords,
}

/// What the overview screen gets from the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Dashboard {
    pub overview: Overview,
    pub findings: Vec<FindingView>,
}

impl Dashboard {
    pub fn new(findings: Vec<Finding>, catalog: &Catalog) -> Self {
        Self {
            overview: Overview::from_findings(&findings),
            findings: findings
                .into_iter()
                .map(|finding| FindingView { words: catalog.words(&finding.text), finding })
                .collect(),
        }
    }
}

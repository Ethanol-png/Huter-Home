use std::sync::Arc;

use hu_core::{Needs, Risk};
use hu_fix::{About, Action, Problem, Reach, Tell};
use serde::{Deserialize, Serialize};

use crate::Windows;

/// The first version of Windows' file sharing (SMB 1), as an optional part of
/// Windows.
const FEATURE: &str = "SMB1Protocol";

/// Whether an optional part of Windows is there. Most need a restart to come or
/// go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Feature {
    On,
    Off,
    OnAfterRestart,
    OffAfterRestart,
}

/// Removes the old file sharing that worms spread through. Very old network drives
/// and printers need it.
pub struct TurnOffOldSharing(pub Arc<dyn Windows>);

impl Action for TurnOffOldSharing {
    const NAME: &'static str = "windows.old-sharing-off";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Feature;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About {
            risk: Risk::Medium,
            needs: Needs { restart: true, ..Needs::default() },
            ..About::protective("settings.done.old-sharing")
        })
    }

    fn read(&self, (): &()) -> Result<Feature, Problem> {
        self.0.feature(FEATURE)
    }

    fn is_done(&self, (): &(), now: &Feature) -> bool {
        matches!(now, Feature::Off | Feature::OffAfterRestart)
    }

    fn apply(&self, (): &(), before: &Feature) -> Result<(), Problem> {
        self.apply_telling(&(), before, &|_| ())
    }

    fn apply_telling(&self, (): &(), _: &Feature, tell: Tell<'_>) -> Result<(), Problem> {
        self.0.set_feature(FEATURE, false, tell)
    }

    fn restore(&self, (): &(), before: &Feature) -> Result<(), Problem> {
        let on = matches!(before, Feature::On | Feature::OnAfterRestart);
        self.0.set_feature(FEATURE, on, &|_| ())
    }
}

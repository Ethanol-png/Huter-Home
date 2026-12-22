//! Newer versions of the installed apps.
//!
//! Windows comes with a package manager, winget. It knows which installed apps
//! have a newer version, downloads the maker's own installer, and checks that
//! the file is the one it expects. Hüter only asks it to, and shows the result.
//! Nothing is downloaded or run by Hüter itself.
//!
//! It runs as the signed-in user. If an installer needs administrator rights,
//! Windows asks for them.

pub mod fake;
mod this_pc;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

use hu_core::{
    ActionGroup, Area, Check, Evidence, Finding, Module, Needs, Risk, Status, TextRef, UndoSupport,
};
use hu_fix::{About, Action, Approval, Problem, Reach};
use serde::{Deserialize, Serialize};

pub use this_pc::this_pc;

/// An installed app with a newer version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "updates/"))]
pub struct Update {
    /// winget's name for the app, such as `Mozilla.Firefox`.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub installed: String,
    pub available: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "updates/"))]
pub enum Progress {
    Waiting,
    /// 0 to 1.
    Downloading {
        done: f64,
    },
    Installing,
}

/// The package manager of one PC. The real one is [`this_pc`], tests use
/// [`fake::Fake`].
pub trait Winget: Send + Sync {
    /// Only reads. Takes a few seconds, because winget first gets its newest list
    /// of apps.
    fn updates(&self) -> Result<Vec<Update>, Problem>;
    /// Installs the newest version of an app that is on the list.
    fn install(&self, id: &str, progress: &mut dyn FnMut(Progress)) -> Result<(), Problem>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichApp {
    pub id: String,
    /// What to call it in the undo history.
    pub name: String,
}

impl From<&Update> for WhichApp {
    fn from(update: &Update) -> Self {
        Self { id: update.id.clone(), name: update.name.clone() }
    }
}

/// What the undo history keeps. There is no way back, so it is only a note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    pub installed: Option<String>,
    /// `None` if the app is up to date.
    pub available: Option<String>,
}

type OnProgress = dyn Fn(&str, Progress) + Send + Sync;

/// Updates one app.
pub struct UpdateApp {
    winget: Arc<dyn Winget>,
    on_progress: Box<OnProgress>,
}

impl UpdateApp {
    pub fn new(winget: Arc<dyn Winget>) -> Self {
        Self { winget, on_progress: Box::new(|_, _| ()) }
    }

    /// Calls this with the app's id as the update moves on.
    #[must_use]
    pub fn telling(mut self, on_progress: impl Fn(&str, Progress) + Send + Sync + 'static) -> Self {
        self.on_progress = Box::new(on_progress);
        self
    }
}

impl Action for UpdateApp {
    const NAME: &'static str = "app.update";
    const REACH: Reach = Reach::User;
    type Params = WhichApp;
    type State = Versions;

    fn about(&self, params: &WhichApp) -> Result<About, Problem> {
        // winget's own rules for an id.
        let is_id = (3..=128).contains(&params.id.len())
            && params.id.contains('.')
            && !params.id.contains(|c: char| {
                c.is_control() || c.is_whitespace() || r#"\/:*?"<>|"#.contains(c)
            });
        if !is_id || params.name.len() > 300 || params.name.contains(char::is_control) {
            return Err(Problem::bad_request("that isn't an app"));
        }
        Ok(About {
            group: ActionGroup::Updates,
            risk: Risk::Low,
            undo: UndoSupport::None,
            needs: Needs { apps_closed: true, ..Needs::default() },
            approval: Approval::Never,
            done: TextRef::new("updates.done").with("app", &params.name),
        })
    }

    fn read(&self, params: &WhichApp) -> Result<Versions, Problem> {
        let update = self.winget.updates()?.into_iter().find(|update| update.id == params.id);
        Ok(match update {
            Some(update) => {
                Versions { installed: Some(update.installed), available: Some(update.available) }
            }
            None => Versions { installed: None, available: None },
        })
    }

    fn is_done(&self, _: &WhichApp, now: &Versions) -> bool {
        now.available.is_none()
    }

    fn apply(&self, params: &WhichApp, _: &Versions) -> Result<(), Problem> {
        self.winget.install(&params.id, &mut |progress| (self.on_progress)(&params.id, progress))
    }

    fn restore(&self, _: &WhichApp, _: &Versions) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }
}

/// Tells whether installed apps have updates.
pub struct UpdatesCheck(pub Arc<dyn Winget>);

impl Check for UpdatesCheck {
    fn id(&self) -> &str {
        "updates.apps"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Updates
    }

    fn run(&self) -> Finding {
        let finding =
            |status, text| Finding::new(self.id(), self.module(), self.area(), status, text);
        match self.0.updates() {
            Ok(updates) if updates.is_empty() => {
                finding(Status::Good, TextRef::new("updates.apps.none"))
            }
            Ok(updates) => {
                let count = updates.len().to_string();
                let text = if updates.len() == 1 {
                    TextRef::new("updates.apps.one").with("app", &updates[0].name)
                } else {
                    TextRef::new("updates.apps.some").with("count", count)
                };
                updates.iter().fold(finding(Status::Attention, text), |finding, update| {
                    let versions = format!("{} to {}", update.installed, update.available);
                    finding.with_evidence(Evidence::private(&update.name, versions))
                })
            }
            Err(problem) => finding(Status::Unknown, TextRef::new("updates.apps.unknown"))
                .with_evidence(Evidence::new("Reason", problem.to_string())),
        }
    }
}

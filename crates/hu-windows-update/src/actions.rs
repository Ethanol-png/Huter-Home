use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use hu_core::{ActionGroup, Needs, Risk, TextRef, UndoSupport};
use hu_fix::{About, Action, Approval, Look, Problem, Reach, Tell};
use serde::{Deserialize, Serialize};

use crate::{Hold, Outcome, WindowsUpdates, left_to_windows};

/// One update, as the list named it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichUpdate {
    pub id: String,
    pub revision: i32,
    /// Only shown in the history, and only once the service has found that it
    /// is the update's own name.
    pub title: String,
}

/// An id and revision as they are written in a request and by Windows.
fn checked(which: &WhichUpdate) -> Result<(), Problem> {
    let guid = which.id.len() == 36
        && which.id.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        });
    let title = !which.title.is_empty()
        && which.title.chars().count() <= 300
        && !which.title.contains(char::is_control);
    if guid && which.revision >= 0 && title {
        Ok(())
    } else {
        Err(Problem::bad_request("that isn't a Windows update"))
    }
}

/// What this run of the service installed, and whether a restart finishes it.
/// The app asks right after a change.
#[derive(Clone, Default)]
pub struct Outcomes(Arc<Mutex<HashMap<(String, i32), Outcome>>>);

impl Outcomes {
    fn get(&self, id: &str, revision: i32) -> Option<Outcome> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(&(id.to_ascii_lowercase(), revision)).copied()
    }

    fn note(&self, id: &str, revision: i32, outcome: Outcome) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert((id.to_ascii_lowercase(), revision), outcome);
    }
}

/// Which installation to ask about.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichOutcome {
    pub id: String,
    pub revision: i32,
}

impl Look for Outcomes {
    const NAME: &'static str = "windows.update-outcome";
    type Params = WhichOutcome;
    type Answer = Option<Outcome>;

    fn look(&self, which: &WhichOutcome) -> Result<Option<Outcome>, Problem> {
        Ok(self.get(&which.id, which.revision))
    }
}

/// Downloads and installs one update or, with `DRIVER`, one driver that Windows
/// Update offers. It can't be taken back.
pub struct Install<const DRIVER: bool> {
    windows: Arc<dyn WindowsUpdates>,
    outcomes: Outcomes,
}

/// An update of Windows or of what comes with it.
pub type InstallUpdate = Install<false>;
/// A driver. A wrong one can stop a device from working, so Windows asks an
/// administrator every time.
pub type InstallDriver = Install<true>;

impl<const DRIVER: bool> Install<DRIVER> {
    pub fn new(windows: Arc<dyn WindowsUpdates>, outcomes: Outcomes) -> Self {
        Self { windows, outcomes }
    }
}

impl<const DRIVER: bool> Action for Install<DRIVER> {
    const NAME: &'static str =
        if DRIVER { "windows.install-driver" } else { "windows.install-update" };
    const REACH: Reach = Reach::Pc;
    type Params = WhichUpdate;
    type State = Option<Outcome>;

    fn about(&self, which: &WhichUpdate) -> Result<About, Problem> {
        checked(which)?;
        Ok(About {
            group: ActionGroup::Updates,
            risk: Risk::Medium,
            undo: UndoSupport::None,
            needs: Needs::default(),
            // Only what Windows Update itself offers, after the checks below.
            approval: if DRIVER { Approval::Always } else { Approval::ToUndo },
            done: TextRef::new("windows-update.done").with("update", &which.title),
        })
    }

    fn read(&self, which: &WhichUpdate) -> Result<Option<Outcome>, Problem> {
        Ok(self.outcomes.get(&which.id, which.revision))
    }

    fn is_done(&self, _: &WhichUpdate, outcome: &Option<Outcome>) -> bool {
        outcome.is_some()
    }

    fn apply(&self, which: &WhichUpdate, before: &Option<Outcome>) -> Result<(), Problem> {
        self.apply_telling(which, before, &|_| ())
    }

    fn apply_telling(
        &self,
        which: &WhichUpdate,
        _: &Option<Outcome>,
        tell: Tell<'_>,
    ) -> Result<(), Problem> {
        match self.windows.hold()? {
            Some(Hold::Managed) => return Err(Problem::Managed),
            Some(Hold::Paused) => {
                return Err(Problem::failed(
                    "Windows updates are paused. Resume them in Windows Update first",
                ));
            }
            None => {}
        }
        // The service looks again and applies the rules itself: what the app
        // listed could be old, and other programs can ask too.
        let outcome = self.windows.install(
            &which.id,
            which.revision,
            &|found| {
                if found.title != which.title {
                    return Err(Problem::bad_request("that isn't the name of this update"));
                }
                // Each kind has its own action, so that a driver can't be had
                // without the question that goes with it.
                if found.software == DRIVER {
                    return Err(Problem::bad_request("that is the other kind of update"));
                }
                match left_to_windows(found) {
                    Some(left) => Err(Problem::failed(format!(
                        "Hüter leaves this one to Windows Update, as {}",
                        left.reason()
                    ))),
                    None => Ok(()),
                }
            },
            tell,
        )?;
        self.outcomes.note(&which.id, which.revision, outcome);
        Ok(())
    }

    fn restore(&self, _: &WhichUpdate, _: &Option<Outcome>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, which: &WhichUpdate) -> Option<TextRef> {
        Some(TextRef::new("windows-update.cut-off").with("update", &which.title))
    }
}

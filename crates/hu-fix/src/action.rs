use hu_core::{ActionGroup, Fix, Needs, Risk, TextRef, UndoSupport};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Problem;

/// Whose settings an action changes, and so where it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The signed-in user's own settings. Runs in the app, without
    /// administrator rights.
    User,
    /// The whole PC. Runs in the `hueterd` service.
    Pc,
}

/// When Windows has to ask an administrator before the service acts.
///
/// Any program the user runs can talk to the service, malware included. So
/// anything that could make the PC less safe has to go through Windows' own
/// question, which a program can't answer for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    /// Ask both ways. The default, and right whenever you aren't sure.
    Always,
    /// The change can only make the PC safer, so it doesn't ask. Undoing it
    /// makes the PC less safe, so that does.
    ToUndo,
    /// Harmless both ways.
    Never,
}

/// What an action says about itself for given parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub group: ActionGroup,
    pub risk: Risk,
    pub undo: UndoSupport,
    pub needs: Needs,
    pub approval: Approval,
    /// What the undo history shows once it is done, such as "Turned the
    /// firewall on".
    pub done: TextRef,
}

impl About {
    /// A setting that makes the PC safer and can be put back at any time.
    pub fn protective(done: impl Into<TextRef>) -> Self {
        Self {
            group: ActionGroup::Settings,
            risk: Risk::Low,
            undo: UndoSupport::Full,
            needs: Needs::default(),
            approval: Approval::ToUndo,
            done: done.into(),
        }
    }
}

/// Hears how far a change is, from 0 to 1. `None` means that nobody can tell.
pub type Tell<'a> = &'a dyn Fn(Option<f64>);

/// One kind of change.
///
/// Three rules keep the way back open:
///
/// - [`read`](Action::read) must return everything [`restore`](Action::restore)
///   needs, and fail if it can't read all of it. If it fails, nothing changes.
/// - None of the functions may trust the parameters. A path, name or number in
///   them came from outside.
/// - [`about`](Action::about) refuses parameters that make no sense and touches
///   nothing.
pub trait Action: Send + Sync + 'static {
    /// Stable, in the form `area.verb-thing`, such as `firewall.turn-on`. It is
    /// stored in the undo history, so it never changes once released.
    const NAME: &'static str;
    const REACH: Reach;

    /// Use `#[serde(deny_unknown_fields)]`, and `()` if there are none.
    type Params: Serialize + DeserializeOwned;
    /// The state before and after. Two states are equal if there is no
    /// difference worth undoing.
    type State: Serialize + DeserializeOwned + PartialEq;

    /// Checks the parameters and describes the change.
    fn about(&self, params: &Self::Params) -> Result<About, Problem>;

    /// Reads the state now. Changes nothing.
    fn read(&self, params: &Self::Params) -> Result<Self::State, Problem>;

    /// Whether this state is what the action is for. Asked before the change, to
    /// skip it, and afterwards, to see that it worked.
    fn is_done(&self, params: &Self::Params, now: &Self::State) -> bool;

    /// Makes the change.
    fn apply(&self, params: &Self::Params, before: &Self::State) -> Result<(), Problem>;

    /// The same for a change that takes more than a few seconds. Write this one
    /// if there is progress to tell, and let `apply` call it.
    fn apply_telling(
        &self,
        params: &Self::Params,
        before: &Self::State,
        _tell: Tell<'_>,
    ) -> Result<(), Problem> {
        self.apply(params, before)
    }

    /// Puts everything back as it was in `before`.
    fn restore(&self, params: &Self::Params, before: &Self::State) -> Result<(), Problem>;

    /// What the history says when the program stopped in the middle of this
    /// change. Write it for a change that [`read`](Action::read) can't see
    /// afterwards, such as a clean-up. Without it, such a change is taken for one
    /// that never happened.
    fn interrupted(&self, _params: &Self::Params) -> Option<TextRef> {
        None
    }

    /// The offer to put on a finding.
    fn offer(&self, params: &Self::Params) -> Result<Fix, Problem> {
        let about = self.about(params)?;
        let needs = Needs { admin: Self::REACH == Reach::Pc, ..about.needs };
        let params = serde_json::to_value(params).map_err(Problem::bad_request)?;
        Ok(Fix::new(Self::NAME, about.group, about.risk, about.undo).needing(needs).with(params))
    }
}

/// Something that only reads, for what a normal user can't read. It runs in the
/// service and never changes anything.
///
/// Everyone who is signed in can ask, so it must not hand out one user's
/// private data to another.
pub trait Look: Send + Sync + 'static {
    /// Stable, in the form `area.thing`, such as `remote.failed-sign-ins`.
    const NAME: &'static str;
    type Params: DeserializeOwned;
    type Answer: Serialize;

    fn look(&self, params: &Self::Params) -> Result<Self::Answer, Problem>;
}

//! Windows' own updates and drivers: what Windows Update offers this PC, and
//! installing what the person picked.
//!
//! Hüter uses the update source the PC is already set to. It never accepts a
//! licence, never restarts the PC, never installs a new version of Windows, and
//! keeps its hands off while updates are paused or managed by an organisation.

mod actions;
pub mod fake;
mod judge;
mod this_pc;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

use hu_fix::{Actions, Problem, Tell};
use serde::{Deserialize, Serialize};

pub use actions::{Install, InstallDriver, InstallUpdate, Outcomes, WhichUpdate};
pub use judge::{Left, left_to_windows, paused_until};
pub use this_pc::this_pc;

/// What Windows says about one update it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Windows Update's id for it, a GUID.
    pub id: String,
    pub revision: i32,
    pub title: String,
    /// The most it may download.
    pub bytes: u64,
    /// Not a driver.
    pub software: bool,
    /// A new version of Windows itself.
    pub upgrade: bool,
    /// Its licence hasn't been accepted on this PC.
    pub licence_waiting: bool,
    /// Its installer may stop and ask something.
    pub asks_questions: bool,
    /// Its installer always restarts the PC to finish.
    pub always_restarts: bool,
    /// Windows would install it by itself.
    pub automatic: bool,
    /// Windows calls it optional, such as a preview of next month's fixes.
    pub optional: bool,
}

/// Why Hüter leaves updates alone altogether.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The person, or their PC's settings, paused updates.
    Paused,
    /// An organisation decides what is installed.
    Managed,
}

/// How an installation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Installed,
    /// Installed as far as it can be until the PC restarts.
    AfterRestart,
}

/// Decides whether an update found again may be installed.
pub type Allow<'a> = &'a dyn Fn(&Candidate) -> Result<(), Problem>;

/// The updates of one PC. The real one is [`this_pc`], tests use [`fake::Fake`].
pub trait WindowsUpdates: Send + Sync {
    /// Whether Windows' settings say to leave updates alone.
    fn hold(&self) -> Result<Option<Hold>, Problem>;
    /// The updates and drivers Windows offers and hasn't installed. Asks
    /// Windows Update, which can take minutes. Changes nothing.
    fn pending(&self) -> Result<Vec<Candidate>, Problem>;
    /// Downloads and installs one update that is offered now, if `allow` says it
    /// may be. Never restarts.
    fn install(
        &self,
        id: &str,
        revision: i32,
        allow: Allow<'_>,
        tell: Tell<'_>,
    ) -> Result<Outcome, Problem>;
}

/// Everything in this crate, for the service.
pub fn actions(windows: &Arc<dyn WindowsUpdates>) -> Actions {
    let outcomes = Outcomes::default();
    Actions::new()
        .with(InstallUpdate::new(Arc::clone(windows), outcomes.clone()))
        .with(InstallDriver::new(Arc::clone(windows), outcomes.clone()))
        .with_look(outcomes)
}

//! Windows' own upkeep, which needs administrator rights: a restore point,
//! clearing what Windows Update leaves behind, checking Windows' own files and
//! tidying the drives.
//!
//! Every task is one of Windows' own tools with fixed arguments. Nothing here
//! takes a path, a drive letter or any other word from the app.

mod actions;
pub mod fake;
#[cfg_attr(not(windows), allow(dead_code))] // Only Windows asks.
mod read;
mod this_pc;

use std::sync::{Arc, Mutex, PoisonError};

use hu_fix::{Actions, Look, Problem, Tell};
use serde::{Deserialize, Serialize};

pub use actions::{CheckFiles, CleanComponents, ClearDownloads, MakeRestorePoint, OptimizeDrives};
pub use this_pc::this_pc;

/// How long Windows counts a restore point as recent. It makes no second one in
/// that time, unless a registry value says otherwise.
pub const RECENT_SECONDS: i64 = 24 * 60 * 60;

/// What a check of Windows' own files came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileCheck {
    /// Nothing was damaged.
    Intact,
    /// Damaged files were found and Windows replaced all of them.
    Repaired,
    /// Some are still damaged.
    Damaged,
    /// The checks ran, and what they found couldn't be read.
    Unknown,
}

/// Where the last check leaves its result, for the app to ask about.
pub type Found = Arc<Mutex<Option<FileCheck>>>;

/// The upkeep of one PC. The real one is [`this_pc`], tests use [`fake::Fake`].
pub trait Maintenance: Send + Sync {
    /// When the newest restore point was made, in seconds since 1970.
    fn newest_restore_point(&self) -> Result<Option<i64>, Problem>;
    /// Fails if System Protection is off. It is never switched on for the person.
    fn make_restore_point(&self) -> Result<(), Problem>;
    /// Whether Windows waits for a restart to finish an earlier change.
    fn restart_pending(&self) -> Result<bool, Problem>;
    /// Removes the old versions of updated parts of Windows. Can take half an
    /// hour. Updates that are installed stay installed.
    fn clean_components(&self, tell: Tell<'_>) -> Result<(), Problem>;
    /// Empties the store of downloaded updates that Windows shares with other PCs.
    fn clear_downloads(&self) -> Result<(), Problem>;
    /// Has Windows check the files it is made of and replace the damaged ones
    /// with good copies, which it may download. Can take an hour.
    fn check_files(&self) -> Result<FileCheck, Problem>;
    /// Lets Windows do what suits each drive: a trim for a solid-state drive,
    /// defragmenting for a spinning one.
    fn optimize_drives(&self) -> Result<(), Problem>;
}

/// Everything in this crate, for the service.
pub fn actions(windows: &Arc<dyn Maintenance>) -> Actions {
    let found = Found::default();
    Actions::new()
        .with(MakeRestorePoint(Arc::clone(windows)))
        .with(CleanComponents::new(Arc::clone(windows)))
        .with(ClearDownloads::new(Arc::clone(windows)))
        .with(CheckFiles::new(Arc::clone(windows), Arc::clone(&found)))
        .with_look(LastFileCheck(found))
        .with(OptimizeDrives::new(Arc::clone(windows)))
        .with_look(Upkeep(Arc::clone(windows)))
}

/// What the app needs to know before it offers these tasks. Windows only tells
/// an administrator about restore points, so the service looks.
pub struct Upkeep(pub Arc<dyn Maintenance>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Whether this edition of Windows has restore points at all.
    pub can_restore: bool,
    /// When the newest restore point was made, in seconds since 1970.
    pub restore_point: Option<i64>,
    pub restart_pending: bool,
}

impl Look for Upkeep {
    const NAME: &'static str = "windows.upkeep";
    type Params = ();
    type Answer = State;

    fn look(&self, (): &()) -> Result<State, Problem> {
        let (can_restore, restore_point) = match self.0.newest_restore_point() {
            Ok(newest) => (true, newest),
            Err(Problem::Unsupported) => (false, None),
            Err(problem) => return Err(problem),
        };
        Ok(State { can_restore, restore_point, restart_pending: self.0.restart_pending()? })
    }
}

/// What the last check of Windows' files found, if one has finished since the
/// service started.
pub struct LastFileCheck(pub Found);

impl Look for LastFileCheck {
    const NAME: &'static str = "windows.file-check";
    type Params = ();
    type Answer = Option<FileCheck>;

    fn look(&self, (): &()) -> Result<Option<FileCheck>, Problem> {
        Ok(*self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

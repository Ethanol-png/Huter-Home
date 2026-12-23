//! The steps of a Deep Clean. None of them has administrator rights: what needs
//! them is asked of the Hüter service, through what the app hands each step.

mod chores;
mod health;
mod junk;
mod leftovers;
mod recycle_bin;
mod startup;
mod system_updates;
mod threats;
mod updates;

pub use chores::{Chore, Chores, Ran};
pub use health::{Health, Repairs};
pub use junk::Junk;
pub use leftovers::{Leftovers, Moved, Orphaned};
pub use recycle_bin::{Bin, Emptying, ThisBin};
pub use startup::Startups;
pub use system_updates::{Installed, SystemUpdate, SystemUpdates};
pub use threats::{Sort, Threat, Threats};
pub use updates::{AppUpdates, Pending};

//! The steps of a Deep Clean that need no administrator rights.

mod health;
mod junk;
mod recycle_bin;
mod startup;
mod updates;

pub use health::{Health, Repairs};
pub use junk::Junk;
pub use recycle_bin::{Bin, Emptying, ThisBin};
pub use startup::Startups;
pub use updates::{AppUpdates, Pending};

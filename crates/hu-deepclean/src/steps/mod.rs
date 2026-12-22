//! The steps of a Deep Clean that need no administrator rights.

mod health;
mod junk;
mod recycle_bin;
mod startup;

pub use health::Health;
pub use junk::Junk;
pub use recycle_bin::{Bin, Emptying, ThisBin};
pub use startup::Startups;

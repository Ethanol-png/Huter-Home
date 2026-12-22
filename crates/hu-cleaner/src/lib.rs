//! Hüter's cleaner.
//!
//! Three promises shape this crate:
//!
//! 1. **Allow-list only.** A junk clean can only move files that a built-in
//!    [`rules`] entry names. [`guard`] checks every path twice: when the
//!    preview is made and again right before the file moves.
//! 2. **Preview first.** [`junk::preview`] only reads. [`junk::apply`] takes the
//!    item numbers from that preview, never a path, and skips any file that
//!    changed after the user saw it.
//! 3. **Undo.** Nothing is deleted on the first pass. Files move to the
//!    [`holding`] area, where they can be restored for seven days.
//!
//! Large files and duplicates are the user's own files. They're never selected
//! for the user, and they leave through [`picked`], which has its own checks.
//! What an uninstalled app left behind goes through [`left_behind`].

pub mod browsers;
pub mod duplicates;
pub mod guard;
pub mod holding;
pub mod junk;
pub mod large;
pub mod left_behind;
pub mod locations;
pub mod map;
pub mod path_serde;
pub mod picked;
pub mod recycle_bin;
pub mod rules;
pub mod survey;

mod os;
mod run;
mod walk;

pub use guard::{Guard, SkipReason};
pub use holding::{BatchId, HoldingArea};
pub use locations::Locations;
pub use run::{Control, Progress, Skipped};

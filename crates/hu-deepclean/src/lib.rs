//! Deep Clean: scan, review, apply.
//!
//! 1. **Scan** only reads. Each [`Step`] says what it would do, as [`Item`]s.
//! 2. **Review**: the person ticks items. Low-risk junk starts out ticked;
//!    their own files, uninstalls and start-up changes never do.
//! 3. **Apply** does what is ticked and nothing else, and keeps a way back. If a
//!    restore point was ticked and can't be made, it stops before changing
//!    anything, so that the person can decide.
//!
//! The [`Engine`] runs the steps in order, estimates how long they take from
//! this PC's earlier runs, and can pause, skip a step or stop.

mod compare;
mod engine;
mod estimate;
mod plain;
mod progress;
mod review;
mod switches;

pub mod steps;

pub use compare::{After, Compared, compare};
pub use engine::{Engine, Report};
pub use estimate::{History, Phase, Timing};
pub use progress::{Paused, Progress, Row, State};
pub use review::{Choice, Done, Failed, Item, Review, Saved, StepId};
pub use switches::{Ctx, Switches};

/// One part of a Deep Clean, shown as one row of the progress screen.
pub trait Step: Send {
    fn id(&self) -> StepId;

    /// Looks and recommends. Changes nothing.
    fn find(&mut self, ctx: &Ctx<'_>) -> Result<Vec<Item>, String>;

    /// Does what the person ticked among what [`Step::find`] returned. Choices
    /// that name nothing from that list are ignored.
    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String>;

    /// The files behind an item, a page at a time, for the file-by-file list.
    fn files(&self, _key: &str, _from: usize, _count: usize) -> Vec<hu_cleaner::junk::Line> {
        Vec::new()
    }

    /// Full paths of the items the person set apart, so that a saved review
    /// still knows them after the next scan.
    fn paths(&self, _key: &str, _ids: &std::collections::BTreeSet<u32>) -> Vec<String> {
        Vec::new()
    }

    /// The reverse of [`Step::paths`].
    fn ids(&self, _key: &str, _paths: &[String]) -> std::collections::BTreeSet<u32> {
        Default::default()
    }
}

//! Shared types for Hüter Home.
//!
//! Every engine crate reports what it saw as [`Finding`]s, offers changes as
//! [`Fix`]es, and leaves an [`UndoRecord`] for each change it made. The app
//! turns those into the dashboard with [`Overview`] and into words with
//! [`Catalog`].
//!
//! This crate does no I/O and knows nothing about Windows, so that every other
//! crate can depend on it.

mod check;
mod copy;
mod finding;
mod fix;
mod module;
mod score;
mod text;
mod view;

pub use check::{Check, run_checks};
pub use copy::{Catalog, CopyError, PlainWords, TextRef};
pub use finding::{Evidence, Finding, Status};
pub use fix::{ActionGroup, Fix, Needs, Risk, UndoRecord, UndoState, UndoSupport};
pub use module::{Area, Module};
pub use score::{AreaScore, Counts, Overview, URGENT_CAP, Verdict};
pub use text::plain_line;
pub use view::{Dashboard, FindingView};

/// Version of the shared JSON shapes. Raise it when a field changes meaning or
/// goes away; adding an optional field doesn't need a new version.
pub const SCHEMA_VERSION: u32 = 1;

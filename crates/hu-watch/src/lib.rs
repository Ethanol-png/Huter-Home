//! Notices what changes on this PC, and decides what is worth an alert.
//!
//! [`look::look`] reads, [`Watcher::compare`] says what is new since the last
//! look. Nothing here changes the PC or shows anything by itself.

pub mod downloads;
pub mod journal;
pub mod look;
pub mod senses;
pub mod service;
pub mod settings;
pub mod signature;
pub mod tools;
mod watcher;

pub use journal::Journal;
pub use look::{Look, look};
pub use watcher::{Event, Judge, Level, Memory, Watcher};

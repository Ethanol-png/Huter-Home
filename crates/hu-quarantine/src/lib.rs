//! Quarantine: flagged files go in encrypted, and can come back unchanged.
//!
//! ```text
//! <quarantine>/key                    32 random bytes, made on first use
//! <quarantine>/<id>/item.json         what it was, where from, and why
//! <quarantine>/<id>/content.huq       the encrypted file
//! ```
//!
//! The encryption is there so that the file can't run, and so that no other
//! program reacts to it. It doesn't hide the file from someone who can read
//! the folder, because the key is in it. The format is in
//! `docs/formats/quarantine.md`.
//!
//! A file is only removed from its old place after its encrypted copy was read
//! back and matched. So a crash at any moment leaves the file in at least one
//! of the two places.

#![forbid(unsafe_code)]

mod id;
mod item;
mod os;
mod store;

pub use id::ItemId;
pub use item::{Item, State};
pub use store::{Error, IfTaken, Quarantine};

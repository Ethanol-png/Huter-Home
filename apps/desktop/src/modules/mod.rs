//! One file per module, holding the commands its screen calls. Keep them thin:
//! the work belongs in the module's own crate.

pub mod clean;
pub mod drive;
pub mod files;
pub mod network;
pub mod overview;
pub mod protect;
pub mod speed;
pub mod startup;
pub mod undo;

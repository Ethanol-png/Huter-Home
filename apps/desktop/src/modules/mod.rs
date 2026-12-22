//! One file per module, holding the commands its screen calls. Keep them thin:
//! the work belongs in the module's own crate.

pub mod drive;
pub mod network;
pub mod overview;

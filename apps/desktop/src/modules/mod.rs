//! One file per module, holding the commands its screen calls. Keep them thin:
//! the work belongs in the module's own crate.

pub mod backup;
pub mod drive;
pub mod overview;
pub mod shred;

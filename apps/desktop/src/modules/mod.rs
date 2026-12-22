//! One file per module, holding the commands its screen calls. Keep them thin:
//! the work belongs in the module's own crate.

pub mod apps;
pub mod clean;
pub mod deep;
pub mod drive;
pub mod files;
pub mod overview;
pub mod protect;
pub mod router;
pub mod speed;
pub mod startup;
pub mod this_pc;
pub mod undo;

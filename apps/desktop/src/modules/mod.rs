//! One file per module, holding the commands its screen calls. Keep them thin:
//! the work belongs in the module's own crate.

pub mod app_update;
pub mod apps;
pub mod backup;
pub mod clean;
pub mod deep;
pub mod drive;
pub mod files;
pub mod fixes;
pub mod folder_lock;
pub mod guides;
pub mod health_report;
pub mod network;
pub mod overview;
pub mod own_data;
pub mod passwords;
pub mod permissions;
pub mod photo;
pub mod protect;
pub mod router;
pub mod sandbox;
pub mod scan;
pub mod secrets;
pub mod settings_views;
pub mod shred;
pub mod speed;
pub mod startup;
pub mod this_pc;
pub mod trust;
pub mod undo;
pub mod updates;
pub mod watch;

//! Windows' own security and privacy settings, switched to their safe side.
//!
//! Most of them are values in the registry, listed in [`Setting`] and
//! [`MySetting`]. The firewall, Windows Update's service and the old file sharing
//! have an action of their own. All of them can be undone.
//!
//! None of them makes a PC less safe: a value that is already good is never
//! touched, and a setting that a policy decides is left alone.

pub mod fake;
mod firewall;
mod old_sharing;
mod setting;
mod update_service;
mod windows;

use std::sync::Arc;

use hu_fix::Actions;

pub use firewall::{Firewall, TurnOnFirewall};
pub use old_sharing::{Feature, TurnOffOldSharing};
pub use setting::{ChangeMySetting, ChangeSetting, MySetting, Setting, WhichMine, WhichSetting};
pub use update_service::TurnOnUpdates;
pub use windows::{Data, Hive, Place, Windows, this_pc};

/// Everything in this crate, for the app and the service.
pub fn actions(pc: &Arc<dyn Windows>) -> Actions {
    Actions::new()
        .with(ChangeSetting(Arc::clone(pc)))
        .with(ChangeMySetting(Arc::clone(pc)))
        .with(TurnOnFirewall(Arc::clone(pc)))
        .with(TurnOnUpdates(Arc::clone(pc)))
        .with(TurnOffOldSharing(Arc::clone(pc)))
}

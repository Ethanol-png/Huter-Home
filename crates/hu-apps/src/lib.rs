//! Installed apps, and getting rid of them completely.
//!
//! 1. [`installed`] lists the apps Windows knows about.
//! 2. [`uninstall`] starts an app's own uninstaller. Hüter never removes an app
//!    itself, because only the app knows what it put where.
//! 3. [`leftovers`] then looks for what stayed behind: folders, shortcuts and
//!    registry keys that carry the name of this app and of no other. All of it
//!    can be put back for seven days.
//!
//! [`unused`] lists program folders that nothing seems to use, and
//! [`orphaned`] says which few of them are safe enough to move away.

pub mod installed;
pub mod keys;
pub mod leftovers;
pub mod names;
pub mod orphaned;
pub mod uninstall;
pub mod unused;

#[cfg(windows)]
mod windows;

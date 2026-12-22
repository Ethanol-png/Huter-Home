//! Finds known malware and adware, as a second opinion next to Microsoft
//! Defender.
//!
//! A scan has three stages, and only the last one looks inside a file:
//!
//! 1. [`walk`] lists files. It never follows links and never makes a cloud
//!    drive download anything.
//! 2. The file is read here, and its SHA-256 is compared with [`hashes`].
//! 3. Its bytes, and nothing else, go to `hu-scan-worker`, a separate process
//!    without rights that matches rules. It never learns the file's name and
//!    can't open files. If a file makes it crash or hang, [`pool`] notes that
//!    the file couldn't be checked and starts a new worker.
//!
//! This crate only reads. Moving a file away is `hu-quarantine`'s job, after
//! the person asked for it.

#![forbid(unsafe_code)]

pub mod allow;
pub mod bundle;
pub mod clamav;
pub mod defender;
mod finding;
pub mod hashes;
pub mod last;
mod outside;
pub mod places;
pub mod pool;
pub mod protocol;
pub mod report;
pub mod scan;
pub mod walk;

pub use finding::finding;
pub use last::LastScan;
pub use report::{Detection, Engine, Found, Kind, NotChecked, Report, Why};
pub use scan::{Progress, Scanner};

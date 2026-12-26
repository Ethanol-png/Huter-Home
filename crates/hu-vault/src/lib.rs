//! Huter Drive: an encrypted vault that lives in an ordinary folder.
//!
//! The folder can sit on any USB stick or on the PC. Nothing is formatted and
//! nothing outside the folder is touched, so making a vault never erases
//! what's already on a drive. Files are encrypted one by one; the format is
//! written down in `docs/formats/drive-v1.md`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "drives")]
pub mod drives;
mod error;
mod files;
pub mod folder;
mod header;
mod index;
pub mod local;
pub mod loose;
pub mod menu;
mod path;
pub mod travel;
pub mod trust;
mod vault;

/// The cryptography underneath, for callers that set up keys and codes.
pub use hu_crypto as crypto;

pub use error::{Result, VaultError};
pub use header::{DriveId, Method};
pub use path::VaultPath;
pub use vault::{
    AddReport, CheckReport, Created, Entry, FileReader, Info, NewMethod, NewVault, SecondFactor,
    Secret, VAULT_FOLDER, Vault,
};

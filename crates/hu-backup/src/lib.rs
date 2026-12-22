//! Encrypted backups with several versions.
//!
//! A backup is a [`hu_vault::Vault`] in a folder called `Huter Backup`, with a
//! fixed layout inside. So it opens the same ways as an encrypted drive, uses
//! the same ciphers, and gets the same care when a stick is unplugged. The
//! layout is written down in `docs/formats/backup-v1.md`.
//!
//! Contents are stored in pieces. A file that hasn't changed is never stored
//! again: each version only lists where its files are.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod backup;
mod pack;
pub mod record;
mod version;

pub use backup::{
    BACKUP_FOLDER, Backup, CheckReport, Created, Progress, RESTORE_FOLDER, RestoreReport, Row,
    RunReport, Tried, VersionInfo, in_folder,
};
pub use hu_vault::{Entry, VaultError as Error, VaultPath};

/// Results use the vault's own errors.
pub type Result<T> = hu_vault::Result<T>;

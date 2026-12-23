//! The drives plugged into this PC, for the "choose a USB stick" list.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sysinfo::Disks;

use crate::{Info, VAULT_FOLDER, Vault};

/// A drive a vault can go on.
#[derive(Debug, Clone, Serialize)]
pub struct PluggedIn {
    /// Where it shows up, such as `E:\` or `/media/me/STICK`.
    pub path: PathBuf,
    /// The label it was given, if any.
    pub label: String,
    /// `exfat`, `ntfs` and so on.
    pub file_system: String,
    /// Size in bytes.
    pub total: u64,
    /// Free space in bytes.
    pub free: u64,
    /// The largest single file this format can hold, if there is a limit.
    pub largest_file: Option<u64>,
    /// Whether it can be written to.
    pub read_only: bool,
    /// The Huter Drive on it, if there is one.
    pub vault: Option<Info>,
}

/// Lists removable drives. Only reads; never changes anything on them.
pub fn plugged_in() -> Vec<PluggedIn> {
    Disks::new_with_refreshed_list()
        .iter()
        .filter(|disk| disk.is_removable())
        .map(|disk| {
            let path = disk.mount_point().to_path_buf();
            let file_system = disk.file_system().to_string_lossy().to_lowercase();
            PluggedIn {
                label: disk.name().to_string_lossy().into_owned(),
                largest_file: largest_file(&file_system),
                total: disk.total_space(),
                free: disk.available_space(),
                read_only: disk.is_read_only(),
                vault: Vault::inspect(&path.join(VAULT_FOLDER)).ok(),
                file_system,
                path,
            }
        })
        .collect()
}

/// The USB stick a vault is on: the folder above it, if that is the top of a
/// removable drive and the vault has the folder a stick gets.
pub fn stick_of(vault: &Path) -> Option<PathBuf> {
    let top = vault.parent().filter(|_| vault.file_name() == Some(VAULT_FOLDER.as_ref()))?;
    let real = fs::canonicalize(top).ok()?;
    plugged_in()
        .iter()
        .any(|drive| fs::canonicalize(&drive.path).is_ok_and(|path| path == real))
        .then(|| top.to_path_buf())
}

/// FAT32 can't hold files of 4 GiB or more, which surprises people.
fn largest_file(file_system: &str) -> Option<u64> {
    matches!(file_system, "fat32" | "vfat" | "fat" | "msdos").then_some(u64::from(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_drives_works_and_fat_has_its_limit() {
        let _ = plugged_in();
        assert_eq!(largest_file("vfat"), Some(4_294_967_295));
        assert_eq!(largest_file("exfat"), None);
    }
}

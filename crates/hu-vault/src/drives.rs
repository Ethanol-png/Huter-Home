//! The drives plugged into this PC, for the "choose a USB stick" list.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sysinfo::Disks;

use crate::{Info, VAULT_FOLDER, Vault, folder, local, loose, travel};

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
    /// The names of what lies beside that drive, unencrypted.
    pub loose: Vec<String>,
}

/// Lists removable drives. Only reads; never changes anything on them.
pub fn plugged_in() -> Vec<PluggedIn> {
    Disks::new_with_refreshed_list()
        .iter()
        .filter(|disk| disk.is_removable())
        .map(|disk| {
            let path = disk.mount_point().to_path_buf();
            let file_system = disk.file_system().to_string_lossy().to_lowercase();
            let vault = Vault::inspect(&path.join(VAULT_FOLDER)).ok();
            PluggedIn {
                loose: vault.as_ref().map(|_| loose::names(&path)).unwrap_or_default(),
                label: disk.name().to_string_lossy().into_owned(),
                largest_file: largest_file(&file_system),
                total: disk.total_space(),
                free: disk.available_space(),
                read_only: disk.is_read_only(),
                vault,
                file_system,
                path,
            }
        })
        .collect()
}

/// The removable drive `path` is on, as its top folder. `path` must exist.
pub fn removable_drive_of(path: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(path).ok()?;
    plugged_in()
        .into_iter()
        .filter(|drive| fs::canonicalize(&drive.path).is_ok_and(|top| real.starts_with(top)))
        .map(|drive| drive.path)
        .max_by_key(|top| top.as_os_str().len())
}

/// Whether something saved in `into` would lie unencrypted on the drive that
/// holds `vault`: inside the vault's own folder, or anywhere on its stick.
/// `stick` is the stick's top folder, if the caller knows it already.
pub fn lands_on_the_drive(vault: &Path, stick: Option<&Path>, into: &Path) -> bool {
    // A folder that can't be looked at is treated as the drive's.
    let within = |folder: &Path| local::is_within(into, folder).unwrap_or(true);
    // With the travelling app beside it, the folder above is a stick to all
    // intents, also where the system calls it a fixed disk.
    let travels = vault.parent().filter(|top| top.join(travel::APP_NAME).is_file());
    within(vault)
        || travels.is_some_and(within)
        || stick
            .map(Path::to_path_buf)
            .or_else(|| removable_drive_of(vault))
            .is_some_and(|s| within(&s))
}

/// Whether something saved in the folder `into` would travel with a drive or
/// backup that is made, or already is, at `chosen`: right beside it, inside it,
/// or anywhere on the same stick. What opens a drive must not. `into` must
/// exist; the drive itself may not yet.
pub fn travels_with(chosen: &Path, into: &Path) -> bool {
    travels_on(chosen, removable_drive_of(chosen).as_deref(), into)
}

fn travels_on(chosen: &Path, stick: Option<&Path>, into: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let own = [VAULT_FOLDER, "Huter Backup"];
    let mut chosen = real(chosen);
    // A drive that is open is known by its own folder. What holds it is meant.
    if chosen.file_name().is_some_and(|name| own.iter().any(|own| name == *own)) {
        chosen.pop();
    }
    let into = real(into);
    // A locked folder's vault may not exist yet, and what holds it does.
    if let Some(plain) = folder::folder_for(&chosen)
        && let Some(beside) = chosen.parent()
    {
        let beside = real(beside);
        let inside =
            |path: &Path| path.file_name().is_some_and(|name| into.starts_with(beside.join(name)));
        if into == beside || inside(&chosen) || inside(&plain) {
            return true;
        }
    }
    into == chosen
        || own.iter().any(|own| into.starts_with(chosen.join(own)))
        || stick.is_some_and(|stick| into.starts_with(real(stick)))
        // A stick the system doesn't call removable, known by the app on it.
        || (chosen.join(travel::APP_NAME).is_file() && into.starts_with(&chosen))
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
    fn a_copy_lands_on_the_drive_only_inside_it() {
        let dir = tempfile::tempdir().unwrap();
        let stick = dir.path().join("stick");
        let vault = stick.join(VAULT_FOLDER);
        let pc = dir.path().join("pc");
        for folder in [&vault.join("files"), &stick.join("Photos"), &pc] {
            fs::create_dir_all(folder).unwrap();
        }
        assert!(lands_on_the_drive(&vault, Some(&stick), &vault.join("files")));
        assert!(lands_on_the_drive(&vault, Some(&stick), &stick.join("Photos")));
        assert!(lands_on_the_drive(&vault, Some(&stick), &stick));
        assert!(lands_on_the_drive(&vault, Some(&stick), &dir.path().join("not there")));
        assert!(!lands_on_the_drive(&vault, Some(&stick), &pc));

        // A stick the system doesn't call removable, known by the app on it.
        assert!(!lands_on_the_drive(&vault, None, &stick.join("Photos")));
        fs::write(stick.join(travel::APP_NAME), b"app").unwrap();
        assert!(lands_on_the_drive(&vault, None, &stick.join("Photos")));
        assert!(!lands_on_the_drive(&vault, None, &pc));
    }

    #[test]
    fn what_opens_a_locked_folder_must_not_lie_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("Papers");
        let away = dir.path().join("Keys");
        for folder in [&plain.join("inner"), &away] {
            fs::create_dir_all(folder).unwrap();
        }
        // Before the vault beside it exists.
        let store = folder::store_for(&plain).unwrap();
        for inside in [dir.path(), &plain, &plain.join("inner")] {
            assert!(travels_on(&store, None, inside), "{inside:?}");
        }
        assert!(!travels_on(&store, None, &away));
    }

    #[test]
    fn what_opens_a_drive_must_not_travel_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = dir.path().join("chosen");
        let vault = chosen.join(VAULT_FOLDER);
        let keys = chosen.join("Keys");
        let pc = dir.path().join("pc");
        for folder in [&vault.join("files"), &keys, &pc] {
            fs::create_dir_all(folder).unwrap();
        }
        // Before the drive is made, and by the drive's own folder afterwards.
        for named in [&chosen, &vault] {
            assert!(travels_on(named, None, &chosen), "beside it");
            assert!(travels_on(named, None, &vault.join("files")), "inside it");
            assert!(!travels_on(named, None, &keys), "a folder of its own on the PC");
            assert!(!travels_on(named, None, &pc));
        }
        // On a stick, anywhere on it goes where the drive goes.
        assert!(travels_on(&chosen, Some(&chosen), &keys));
        assert!(!travels_on(&chosen, Some(&chosen), &pc));
        fs::write(chosen.join(travel::APP_NAME), b"app").unwrap();
        assert!(travels_on(&chosen, None, &keys));
    }

    #[test]
    fn listing_drives_works_and_fat_has_its_limit() {
        let _ = plugged_in();
        assert_eq!(largest_file("vfat"), Some(4_294_967_295));
        assert_eq!(largest_file("exfat"), None);
    }
}

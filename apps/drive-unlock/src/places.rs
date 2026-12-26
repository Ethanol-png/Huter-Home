//! Finding encrypted drives.

use std::path::{Path, PathBuf};

use hu_vault::{Info, VAULT_FOLDER, Vault, drives, folder};

/// An encrypted drive that can be opened.
#[derive(Debug, Clone)]
pub struct Place {
    /// The vault's own folder.
    pub folder: PathBuf,
    /// Its name and encryption type.
    pub info: Info,
    /// The top of the USB stick it is on, if it is on one.
    pub stick: Option<PathBuf>,
    /// The folder this vault locks, if it is a locked folder's.
    pub locks: Option<PathBuf>,
}

/// The vault in `dir`, in the `Huter Drive` folder inside it, or beside it if
/// `dir` is a folder that is locked.
pub fn at(dir: &Path) -> Option<Place> {
    let beside = folder::store_for(dir);
    [Some(dir.join(VAULT_FOLDER)), Some(dir.to_path_buf()), beside]
        .into_iter()
        .flatten()
        .find_map(vault_at)
}

fn vault_at(vault: PathBuf) -> Option<Place> {
    let info = Vault::inspect(&vault).ok()?;
    let locks = folder::folder_for(&vault);
    Some(Place { stick: drives::stick_of(&vault), folder: vault, info, locks })
}

/// The locked folders and the drive next to this program first, then those on
/// other USB drives.
pub fn nearby() -> Vec<Place> {
    let program = std::env::current_exe().ok();
    let beside = program.as_deref().and_then(Path::parent);
    let mut places: Vec<Place> = beside
        .map(folder::stores_in)
        .unwrap_or_default()
        .into_iter()
        .filter_map(vault_at)
        .collect();
    let own = beside.and_then(at);
    let others = drives::plugged_in().into_iter().filter_map(|drive| at(&drive.path));
    for place in own.into_iter().chain(others) {
        if places.iter().all(|p| p.info.drive_id != place.info.drive_id) {
            places.push(place);
        }
    }
    places
}

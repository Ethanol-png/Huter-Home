//! Finding encrypted drives.

use std::path::{Path, PathBuf};

use hu_vault::{Info, VAULT_FOLDER, Vault, drives};

/// An encrypted drive that can be opened.
#[derive(Debug, Clone)]
pub struct Place {
    /// The vault's own folder.
    pub folder: PathBuf,
    /// Its name and encryption type.
    pub info: Info,
    /// The top of the USB stick it is on, if it is on one.
    pub stick: Option<PathBuf>,
}

/// The vault in `folder`, or in the `Huter Drive` folder inside it.
pub fn at(folder: &Path) -> Option<Place> {
    [folder.join(VAULT_FOLDER), folder.to_path_buf()].into_iter().find_map(|folder| {
        let info = Vault::inspect(&folder).ok()?;
        Some(Place { stick: drives::stick_of(&folder), folder, info })
    })
}

/// The vault next to this program first, then those on other USB drives.
pub fn nearby() -> Vec<Place> {
    let program = std::env::current_exe().ok();
    let mut places: Vec<Place> =
        program.as_deref().and_then(Path::parent).and_then(at).into_iter().collect();
    for drive in drives::plugged_in() {
        if let Some(place) = at(&drive.path)
            && places.iter().all(|p| p.info.drive_id != place.info.drive_id)
        {
            places.push(place);
        }
    }
    places
}

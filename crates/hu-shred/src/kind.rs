//! What kind of drive files are on, because that decides whether overwriting
//! them does anything.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sysinfo::{DiskKind, Disks};

/// A kind of drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A hard disk that writes over the same place.
    HardDisk,
    /// An SSD or USB stick, which doesn't.
    Flash,
    /// It can't be told, or the file system never writes over old data.
    Unknown,
}

/// File systems that put changed data in a new place.
const COPY_ON_WRITE: [&str; 5] = ["btrfs", "zfs", "apfs", "refs", "bcachefs"];

impl Kind {
    /// The kind that all of these are on. The least reliable one counts.
    pub(crate) fn of(paths: &[PathBuf]) -> Self {
        let disks = Disks::new_with_refreshed_list();
        let drives: Vec<_> = disks
            .iter()
            .map(|disk| {
                let file_system = disk.file_system().to_string_lossy().to_lowercase();
                let kind = match disk.kind() {
                    // USB sticks often say that they are hard disks.
                    _ if disk.is_removable() => Self::Flash,
                    DiskKind::SSD => Self::Flash,
                    DiskKind::HDD if !COPY_ON_WRITE.contains(&&*file_system) => Self::HardDisk,
                    _ => Self::Unknown,
                };
                (disk.mount_point(), kind)
            })
            .collect();
        paths.iter().map(|path| kind_at(path, &drives)).reduce(Self::and).unwrap_or(Self::Unknown)
    }

    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::HardDisk, Self::HardDisk) => Self::HardDisk,
            (Self::Flash, _) | (_, Self::Flash) => Self::Flash,
            _ => Self::Unknown,
        }
    }
}

/// The drive with the longest mount point above the path.
fn kind_at(path: &Path, drives: &[(&Path, Kind)]) -> Kind {
    drives
        .iter()
        .filter(|(mount, _)| path.starts_with(mount))
        .max_by_key(|(mount, _)| mount.components().count())
        .map_or(Kind::Unknown, |(_, kind)| *kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_drive_counts_and_doubt_wins() {
        let drives = [
            (Path::new("/"), Kind::HardDisk),
            (Path::new("/media/stick"), Kind::Flash),
            (Path::new("/data"), Kind::Unknown),
        ];
        assert_eq!(kind_at(Path::new("/home/a"), &drives), Kind::HardDisk);
        assert_eq!(kind_at(Path::new("/media/stick/a"), &drives), Kind::Flash);
        assert_eq!(kind_at(Path::new("/media/sticker/a"), &drives), Kind::HardDisk);
        assert_eq!(kind_at(Path::new("relative"), &drives), Kind::Unknown);
        assert_eq!(Kind::HardDisk.and(Kind::Unknown), Kind::Unknown);
        assert_eq!(Kind::Unknown.and(Kind::Flash), Kind::Flash);
        assert_eq!(Kind::of(&[]), Kind::Unknown);
    }
}

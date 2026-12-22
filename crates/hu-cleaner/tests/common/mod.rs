//! A pretend PC in a temporary folder.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use hu_cleaner::{Guard, HoldingArea, Locations, rules};

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Pc {
    _folder: tempfile::TempDir,
    pub root: PathBuf,
    pub locations: Locations,
    pub holding: HoldingArea,
    pub guard: Guard,
}

impl Pc {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(folder.path()).unwrap();
        let locations = Locations::below(&root);
        for path in [
            locations.local_app_data.as_ref().unwrap().join("Temp"),
            locations.windows.as_ref().unwrap().join("System32"),
            locations.windows.as_ref().unwrap().join("Temp"),
            locations.roaming_app_data.clone().unwrap(),
            locations.program_data.clone().unwrap(),
        ] {
            fs::create_dir_all(path).unwrap();
        }
        for path in locations.personal.iter().chain(&locations.program_files) {
            fs::create_dir_all(path).unwrap();
        }
        let holding =
            HoldingArea::open(&locations.local_app_data.as_ref().unwrap().join("Hueter/Holding"))
                .unwrap();
        let guard = Guard::new(&locations, &[holding.folder()]);
        Self { _folder: folder, root, locations, holding, guard }
    }

    pub fn local(&self, below: &str) -> PathBuf {
        self.locations.local_app_data.as_ref().unwrap().join(below)
    }

    pub fn roaming(&self, below: &str) -> PathBuf {
        self.locations.roaming_app_data.as_ref().unwrap().join(below)
    }

    pub fn windows(&self, below: &str) -> PathBuf {
        self.locations.windows.as_ref().unwrap().join(below)
    }

    pub fn documents(&self, below: &str) -> PathBuf {
        self.locations.personal[1].join(below)
    }

    pub fn rules(&self) -> Vec<rules::Rule> {
        rules::all(&self.locations)
    }

    /// Every file and folder outside the holding area, with its content.
    pub fn snapshot(&self) -> Snapshot {
        let mut found = Snapshot::new();
        collect(&self.root, self.holding.folder(), &mut found);
        found
    }
}

/// `None` for folders, the link target for links, the content for files.
pub type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;

fn collect(folder: &Path, leave_out: &Path, found: &mut Snapshot) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        if path == leave_out {
            continue;
        }
        if kind.is_symlink() {
            let target = fs::read_link(&path).unwrap();
            found.insert(path, Some(target.to_string_lossy().into_owned().into_bytes()));
        } else if kind.is_dir() {
            found.insert(path.clone(), None);
            collect(&path, leave_out, found);
        } else {
            let content = fs::read(&path).unwrap();
            found.insert(path, Some(content));
        }
    }
}

pub fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// A clock that makes everything written so far old enough to clean.
///
/// Files can't be back-dated completely (Windows and Linux both record when a
/// file appeared), so the tests move the present instead.
pub fn in_40_days() -> SystemTime {
    SystemTime::now() + 40 * DAY
}

/// Links to a folder the way malware would without administrator rights.
pub fn link_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(plain(link))
            .arg(plain(target))
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
}

#[cfg(windows)]
fn plain(path: &Path) -> String {
    hu_cleaner::path_serde::readable(path)
}

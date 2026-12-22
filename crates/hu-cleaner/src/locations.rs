//! Where the well-known folders are on this PC.
//!
//! Windows itself is asked for each folder. Environment variables such as
//! `TEMP` are ignored on purpose: a program can set them to anything, including
//! the user's Documents folder.

use std::path::{Path, PathBuf};

/// A folder that a [`crate::rules`] entry may start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    LocalAppData,
    RoamingAppData,
    ProgramData,
    Windows,
}

/// The well-known folders. `None` means this PC doesn't have it, and rules that
/// start there do nothing.
#[derive(Clone, Debug, Default)]
pub struct Locations {
    pub local_app_data: Option<PathBuf>,
    pub roaming_app_data: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub windows: Option<PathBuf>,
    /// Program Files, in every variant this PC has.
    pub program_files: Vec<PathBuf>,
    /// Desktop, Documents, Pictures and so on, wherever they were moved to.
    pub personal: Vec<PathBuf>,
}

impl Locations {
    pub fn base(&self, base: Base) -> Option<&Path> {
        match base {
            Base::LocalAppData => self.local_app_data.as_deref(),
            Base::RoamingAppData => self.roaming_app_data.as_deref(),
            Base::ProgramData => self.program_data.as_deref(),
            Base::Windows => self.windows.as_deref(),
        }
    }

    /// Where the user's own apps keep their files.
    pub fn app_data(&self) -> Vec<PathBuf> {
        // "LocalLow" has no variable of its own. It is always next to "Local".
        let low = self.local_app_data.as_ref().map(|local| local.with_file_name("LocalLow"));
        [self.local_app_data.clone(), self.roaming_app_data.clone(), low]
            .into_iter()
            .flatten()
            .collect()
    }

    /// Asks the operating system. Only Windows is supported so far; elsewhere
    /// this is empty, so no rule applies and nothing can be cleaned.
    pub fn of_this_pc() -> Self {
        crate::os::locations()
    }

    /// A Windows-shaped set of folders below `root`, for tests and demos.
    pub fn below(root: &Path) -> Self {
        let user = root.join("Users").join("sam");
        Self {
            local_app_data: Some(user.join("AppData").join("Local")),
            roaming_app_data: Some(user.join("AppData").join("Roaming")),
            program_data: Some(root.join("ProgramData")),
            windows: Some(root.join("Windows")),
            program_files: vec![root.join("Program Files"), root.join("Program Files (x86)")],
            personal: ["Desktop", "Documents", "Downloads", "Pictures"]
                .iter()
                .map(|name| user.join(name))
                .collect(),
        }
    }
}

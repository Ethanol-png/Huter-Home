//! Folders that are never shredded, whoever asks.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(crate) struct Guard {
    /// Nothing in these, and nothing that contains them.
    system: Vec<PathBuf>,
    /// Files in these are fine, but not the folder as a whole.
    whole: Vec<PathBuf>,
}

impl Guard {
    pub fn of_this_pc() -> Self {
        let mut system: Vec<PathBuf> = if cfg!(windows) {
            ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"]
                .iter()
                .filter_map(std::env::var_os)
                .map(PathBuf::from)
                .collect()
        } else {
            [
                "/bin",
                "/boot",
                "/dev",
                "/etc",
                "/lib",
                "/lib64",
                "/opt",
                "/proc",
                "/sbin",
                "/sys",
                "/usr",
                "/System",
                "/Library",
                "/Applications",
            ]
            .map(PathBuf::from)
            .into()
        };
        // The app's own settings and undo files.
        system.extend(
            dirs::data_local_dir().map(|data| data.join("io.github.ethanol-png.huter-home")),
        );
        Self::new(system, dirs::home_dir().into_iter().collect())
    }

    fn new(system: Vec<PathBuf>, whole: Vec<PathBuf>) -> Self {
        // Folders that aren't there need no protection.
        let real =
            |all: Vec<PathBuf>| all.iter().filter_map(|p| fs::canonicalize(p).ok()).collect();
        Self { system: real(system), whole: real(whole) }
    }

    /// Whether `path` may be shredded. Follows links in the folders above it,
    /// so that a detour doesn't get around this.
    pub fn allows(&self, path: &Path) -> io::Result<bool> {
        let real = fs::canonicalize(path)?;
        let above = |inner: &PathBuf| inner.starts_with(&real);
        Ok(real.parent().is_some()
            && !self.system.iter().any(|s| real.starts_with(s) || above(s))
            && !self.whole.iter().any(above))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_and_whole_home_folders_are_off_limits() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        for folder in ["Windows/System32", "Users/ada/Documents", "Data"] {
            fs::create_dir_all(path(folder)).unwrap();
        }
        let guard = Guard::new(vec![path("Windows"), path("gone")], vec![path("Users/ada")]);
        let allows = |name: &str| guard.allows(&path(name)).unwrap();
        assert!(!allows("Windows") && !allows("Windows/System32"));
        assert!(!allows("Users") && !allows("Users/ada"));
        assert!(!allows(""), "it contains protected folders");
        assert!(allows("Users/ada/Documents") && allows("Data"));
        assert!(!allows("Data/../Windows/System32"));
        assert!(guard.allows(&path("nowhere")).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(path("Windows"), path("Data/detour")).unwrap();
            assert!(!allows("Data/detour/System32"));
        }
    }

    #[test]
    fn this_pc_has_something_to_protect() {
        let guard = Guard::of_this_pc();
        assert!(!guard.system.is_empty());
        let root = if cfg!(windows) { r"C:\" } else { "/" };
        assert!(!guard.allows(Path::new(root)).unwrap());
    }
}

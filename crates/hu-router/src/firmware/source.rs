//! Where firmware is downloaded from.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use time::OffsetDateTime;

use super::TrustedKey;
use super::release::{Checksums, Release, ReleaseError, Title};

/// The lists of the biggest folders are well under this.
const MAX_LIST: u64 = 16 * 1024 * 1024;
/// The largest OpenWrt images are around 100 MB.
const MAX_IMAGE: u64 = 512 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("the download didn't work: {0}")]
    Download(#[from] reqwest::Error),
    /// The server answered, and the file stopped coming.
    #[error("the download broke off")]
    Interrupted(#[source] io::Error),
    #[error("the file can't be saved or read: {0}")]
    File(#[from] io::Error),
    #[error("the download is larger than expected")]
    TooLarge,
    #[error("{0:?} is not a version or chip family name")]
    BadName(String),
    #[error("the version list can't be read")]
    Unreadable,
    #[error(transparent)]
    Release(#[from] ReleaseError),
}

/// One supported router, as the release overview lists it.
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub id: String,
    pub target: String,
    #[serde(default)]
    pub titles: Vec<Title>,
}

/// Somewhere that has OpenWrt's release folders.
///
/// Nothing from a source is trusted: everything is checked against OpenWrt's
/// signature afterwards, so a mirror is as good as the original.
pub trait Source {
    /// Opens a file by its path below the release server's root.
    fn open(&self, path: &str) -> Result<Box<dyn Read>, SourceError>;

    /// The newest stable version. Only a hint: a wrong answer can offer an old
    /// release, never a fake one, and [`crate::flash`] refuses to go back in
    /// versions by accident.
    fn latest(&self) -> Result<String, SourceError> {
        #[derive(Deserialize)]
        struct Versions {
            stable_version: String,
        }
        let text = self.read(".versions.json", MAX_LIST)?;
        let versions: Versions =
            serde_json::from_slice(&text).map_err(|_| SourceError::Unreadable)?;
        check_name(&versions.stable_version, 1)?;
        Ok(versions.stable_version)
    }

    /// Every router a release supports, to look one up by the name on its
    /// label. This list has no signature. It only says which folder to open,
    /// and [`Source::release`] checks that folder.
    fn models(&self, version: &str) -> Result<Vec<Model>, SourceError> {
        #[derive(Deserialize)]
        struct Overview {
            profiles: Vec<Model>,
        }
        check_name(version, 1)?;
        let text = self.read(&format!("releases/{version}/.overview.json"), MAX_LIST)?;
        let overview: Overview =
            serde_json::from_slice(&text).map_err(|_| SourceError::Unreadable)?;
        Ok(overview.profiles)
    }

    fn read(&self, path: &str, limit: u64) -> Result<Vec<u8>, SourceError> {
        let mut out = Vec::new();
        self.open(path)?.take(limit + 1).read_to_end(&mut out).map_err(SourceError::Interrupted)?;
        if out.len() as u64 > limit {
            return Err(SourceError::TooLarge);
        }
        Ok(out)
    }

    /// Fetches and checks the lists of one release folder.
    fn release(
        &self,
        version: &str,
        target: &str,
        key: &TrustedKey,
    ) -> Result<Release, SourceError> {
        check_name(version, 1)?;
        check_name(target, 2)?;
        let folder = format!("releases/{version}/targets/{target}");
        let list = self.read(&format!("{folder}/sha256sums"), MAX_LIST)?;
        let signature = self.read(&format!("{folder}/sha256sums.asc"), 64 * 1024)?;
        let signature = String::from_utf8(signature).map_err(|_| SourceError::Unreadable)?;
        let checksums = Checksums::verified(&list, &signature, key, OffsetDateTime::now_utc())?;
        let profiles = self.read(&format!("{folder}/profiles.json"), MAX_LIST)?;
        Ok(Release::verified(checksums, &profiles, version, target)?)
    }

    /// Saves one image. `progress` gets the bytes so far.
    fn download(
        &self,
        release: &Release,
        name: &str,
        folder: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<PathBuf, SourceError> {
        check_name(name, 1)?;
        let mut from =
            self.open(&format!("releases/{}/targets/{}/{name}", release.version, release.target))?;
        std::fs::create_dir_all(folder)?;
        let path = folder.join(name);
        let mut to = File::create(&path)?;
        let mut done = 0;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let n = from.read(&mut buffer).map_err(SourceError::Interrupted)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > MAX_IMAGE {
                return Err(SourceError::TooLarge);
            }
            to.write_all(&buffer[..n])?;
            progress(done);
        }
        to.sync_all()?;
        Ok(path)
    }
}

/// Version, chip family and file names end up in web addresses and paths.
fn check_name(name: &str, parts: usize) -> Result<(), SourceError> {
    let ok = name.split('/').count() == parts
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        });
    if ok { Ok(()) } else { Err(SourceError::BadName(name.to_owned())) }
}

/// A web server or a folder with OpenWrt's layout.
#[derive(Debug)]
pub enum Mirror {
    Web { base: String, http: reqwest::blocking::Client },
    Folder(PathBuf),
}

impl Mirror {
    pub fn openwrt() -> Result<Self, SourceError> {
        Self::web("https://downloads.openwrt.org")
    }

    pub fn web(base: &str) -> Result<Self, SourceError> {
        let http = reqwest::blocking::Client::builder()
            .https_only(true)
            .user_agent("hueter-home")
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .build()?;
        Ok(Self::Web { base: base.trim_end_matches('/').to_owned(), http })
    }

    pub fn folder(path: impl Into<PathBuf>) -> Self {
        Self::Folder(path.into())
    }
}

impl Source for Mirror {
    fn open(&self, path: &str) -> Result<Box<dyn Read>, SourceError> {
        match self {
            Mirror::Web { base, http } => {
                Ok(Box::new(http.get(format!("{base}/{path}")).send()?.error_for_status()?))
            }
            Mirror::Folder(root) => Ok(Box::new(File::open(root.join(path))?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_leave_the_release_folder() {
        for (name, parts) in [("25.12.7", 1), ("x86/64", 2), ("a_b-c+d.bin", 1)] {
            assert!(check_name(name, parts).is_ok(), "{name}");
        }
        for (name, parts) in [
            ("..", 1),
            ("../../etc", 2),
            ("a/b", 1),
            ("", 1),
            ("x86/", 2),
            (".hidden", 1),
            ("a b", 1),
            ("a?b", 1),
        ] {
            assert!(check_name(name, parts).is_err(), "{name}");
        }
    }

    #[test]
    fn a_download_that_breaks_off_is_not_taken_for_a_bad_file() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("connection reset"))
            }
        }
        impl Source for Broken {
            fn open(&self, _: &str) -> Result<Box<dyn Read>, SourceError> {
                Ok(Box::new(Broken))
            }
        }
        assert!(matches!(Broken.latest(), Err(SourceError::Interrupted(_))));
    }

    #[test]
    fn a_folder_with_an_unsigned_release_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("releases/25.12.7/targets/x86/64");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("sha256sums"), "").unwrap();
        std::fs::write(folder.join("sha256sums.asc"), "nothing").unwrap();
        let result = Mirror::folder(dir.path()).release(
            "25.12.7",
            "x86/64",
            &TrustedKey::openwrt().unwrap(),
        );
        assert!(matches!(result, Err(SourceError::Release(ReleaseError::Signature(_)))));
    }
}

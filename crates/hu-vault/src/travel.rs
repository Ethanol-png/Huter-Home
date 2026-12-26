//! The small app that travels on a stick, next to the vault, and opens it on
//! PCs that don't have Huter.
//!
//! Anyone who holds the stick can swap that app for one that steals the
//! password. Nothing on the stick can prevent that, so Huter compares it with
//! its own copy whenever it sees the stick, and says when they differ.

use std::{
    fs::{self, File},
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{Result, VAULT_FOLDER, Vault, VaultError, files};

/// Its name on the stick.
pub const APP_NAME: &str = if cfg!(windows) { "Open Huter Drive.exe" } else { "Open Huter Drive" };

/// Its name beside a locked folder.
pub const LOCK_APP_NAME: &str = if cfg!(windows) { "HUTERLOCK.exe" } else { "HUTERLOCK" };

/// Puts Huter's copy of the app beside the locked folder whose vault is at
/// `store`, in place of one that may be there, and checks it.
pub fn put_beside(own: &Path, store: &Path) -> Result<PathBuf> {
    Vault::inspect(store)?;
    let beside = store.parent().ok_or(VaultError::NotAVault)?;
    copy_checked(own, beside, LOCK_APP_NAME)
}

/// Copies `own` to `name` in `dir` by way of a side file, and reads it back.
fn copy_checked(own: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    let target = dir.join(name);
    let side = dir.join(format!("{name}.new"));
    let copy = || -> io::Result<()> {
        fs::copy(own, &side)?;
        File::options().write(true).open(&side)?.sync_all()?;
        files::rename(&side, &target)
    };
    copy().inspect_err(|_| {
        let _ = files::remove(&side);
    })?;
    if same_content(File::open(own)?, File::open(&target)?)? {
        Ok(target)
    } else {
        Err(VaultError::DamagedFile(name.to_owned()))
    }
}

/// What is on a stick, compared with Huter's own copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TravelApp {
    /// It isn't there.
    None,
    /// It is exactly the one this Huter would put there.
    Same,
    /// It is another one: older, newer, damaged or swapped.
    Different,
}

/// Compares the app on `stick` with `own`, Huter's copy.
pub fn compare(own: &Path, stick: &Path) -> io::Result<TravelApp> {
    let there = match File::open(stick.join(APP_NAME)) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(TravelApp::None),
        Err(err) => return Err(err),
    };
    let own = File::open(own)?;
    let same = own.metadata()?.len() == there.metadata()?.len() && same_content(own, there)?;
    Ok(if same { TravelApp::Same } else { TravelApp::Different })
}

/// Puts Huter's copy on `stick`, in place of the one that may be there. The
/// stick must have a vault on it.
pub fn put(own: &Path, stick: &Path) -> Result<PathBuf> {
    Vault::inspect(&stick.join(VAULT_FOLDER))?;
    let target = copy_checked(own, stick, APP_NAME)?;
    hide(&stick.join(VAULT_FOLDER));
    Ok(target)
}

/// Tidiness, not security: with the app beside it, the drive's own folder
/// needn't show in Explorer. Anyone who asks for hidden items sees it.
fn hide(folder: &Path) {
    #[cfg(windows)]
    {
        use std::{os::windows::process::CommandExt as _, process::Command};
        const NO_WINDOW: u32 = 0x0800_0000;
        if let Some(windows) = std::env::var_os("SystemRoot") {
            let attrib = Path::new(&windows).join("System32").join("attrib.exe");
            // If it doesn't work, the folder shows, and nothing else changes.
            let _ = Command::new(attrib).arg("+h").arg(folder).creation_flags(NO_WINDOW).status();
        }
    }
    #[cfg(not(windows))]
    let _ = folder;
}

fn same_content(a: File, b: File) -> io::Result<bool> {
    let (mut a, mut b) = (BufReader::new(a), BufReader::new(b));
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(b.read(&mut right)? == 0);
        }
        match b.read_exact(&mut right[..n]) {
            Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            other => other?,
        }
        if left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use hu_crypto::{Cipher, kdf::KdfParams};

    use super::*;
    use crate::{NewMethod, NewVault, trust::MemoryTrustStore};

    #[test]
    fn a_swapped_app_is_noticed_and_replaced() {
        let pc = tempfile::tempdir().unwrap();
        let own = pc.path().join("huter-unlock");
        fs::write(&own, vec![7; 200_000]).unwrap();
        let stick = tempfile::tempdir().unwrap();
        // Not next to a vault: nothing is written.
        assert!(matches!(put(&own, stick.path()), Err(VaultError::NotAVault)));
        assert_eq!(fs::read_dir(stick.path()).unwrap().count(), 0);

        let new = NewVault {
            name: "Stick",
            cipher: Cipher::default(),
            method: NewMethod::Password { password: "otter-lamp-gravel-sunday" },
            kdf: KdfParams::MINIMUM,
        };
        let folder = stick.path().join(VAULT_FOLDER);
        Vault::create(&folder, &new, &MemoryTrustStore::default(), 0).unwrap();
        assert_eq!(compare(&own, stick.path()).unwrap(), TravelApp::None);
        let there = put(&own, stick.path()).unwrap();
        assert_eq!(compare(&own, stick.path()).unwrap(), TravelApp::Same);
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt as _;
            const HIDDEN: u32 = 0x2;
            assert_ne!(fs::metadata(&folder).unwrap().file_attributes() & HIDDEN, 0);
        }

        let mut swapped = vec![7; 200_000];
        swapped[199_999] = 8;
        for other in [swapped, vec![7; 199_999], Vec::new()] {
            fs::write(&there, other).unwrap();
            assert_eq!(compare(&own, stick.path()).unwrap(), TravelApp::Different);
        }
        put(&own, stick.path()).unwrap();
        assert_eq!(compare(&own, stick.path()).unwrap(), TravelApp::Same);
    }
}

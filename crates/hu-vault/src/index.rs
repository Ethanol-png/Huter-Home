//! The encrypted list of what's in the vault.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

use hu_crypto::{Cipher, Key32, stream};
use serde::{Deserialize, Serialize};

use crate::{Result, VaultError, VaultPath, files, header::DriveId};

const CONTEXT: &[u8] = b"huter-drive/v1/index";
const MAX_INDEX: u64 = 512 * 1024 * 1024;
const CURRENT: &str = "index.huter";
const SIDE: &str = "index.new";
const BACKUP: &str = "index.backup";

/// Names one encrypted file. Same shape as a drive id: 16 random bytes.
pub(crate) type FileId = DriveId;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Index {
    /// Goes up by one with every save, so the newest copy can be told apart.
    pub generation: u64,
    pub files: BTreeMap<VaultPath, FileEntry>,
    /// Folders that exist even when empty.
    pub folders: BTreeSet<VaultPath>,
    /// Files that were removed but may still be on the stick, because it was
    /// pulled out before the deletion finished.
    pub removed: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileEntry {
    pub id: FileId,
    pub size: u64,
    /// Seconds since 1970, if known.
    pub modified: Option<u64>,
}

impl Index {
    /// Reads the newest copy that is intact.
    pub fn load(folder: &Path, cipher: Cipher, drive_key: &Key32, drive: DriveId) -> Result<Self> {
        let key = index_key(drive_key, drive);
        let read = |name: &str| -> io::Result<Option<Self>> {
            let sealed = match files::read_limited(&folder.join(name), MAX_INDEX) {
                Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
                other => other?,
            };
            Ok(stream::open(cipher, &key, CONTEXT, &sealed)
                .ok()
                .and_then(|plain| serde_json::from_slice(&plain).ok()))
        };
        let mut newest: Option<Self> = None;
        for name in [CURRENT, SIDE, BACKUP] {
            if let Some(copy) = read(name)?
                && newest.as_ref().is_none_or(|n| copy.generation > n.generation)
            {
                newest = Some(copy);
            }
        }
        newest.ok_or(VaultError::DamagedIndex)
    }

    /// Saves a new copy, keeping the previous one as the backup.
    pub fn save(
        &mut self,
        folder: &Path,
        cipher: Cipher,
        drive_key: &Key32,
        drive: DriveId,
    ) -> Result<()> {
        self.generation += 1;
        let plain = zeroize::Zeroizing::new(serde_json::to_vec(self).map_err(io::Error::from)?);
        let sealed = stream::seal(cipher, &index_key(drive_key, drive), CONTEXT, &plain)?;
        let current = folder.join(CURRENT);
        let side = folder.join(SIDE);
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&side)?;
            file.write_all(&sealed)?;
            file.sync_all()?;
        }
        match std::fs::rename(&current, folder.join(BACKUP)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err.into()),
            _ => {}
        }
        std::fs::rename(&side, &current)?;
        files::sync_parent(&current);
        Ok(())
    }
}

fn index_key(drive_key: &Key32, drive: DriveId) -> Key32 {
    drive_key.derive(&drive.0, &[CONTEXT])
}

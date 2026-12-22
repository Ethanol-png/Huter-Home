use std::collections::HashSet;
use std::io::Read;

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::{FileEntry, Kind, Manifest};

/// The manifest format this version understands.
const SCHEMA: u32 = 1;
/// Manifests are a few kilobytes. Anything larger isn't one.
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("no release key is built into this version, so updates can't be checked")]
    NoTrustedKey,
    #[error("the release key {0:?} is not a minisign public key")]
    BadKey(String),
    #[error("the signature doesn't match any key Hüter trusts")]
    BadSignature,
    #[error("the manifest can't be read: {0}")]
    Malformed(String),
    #[error("this is for {found:?} on the {channel:?} channel, not what was asked for")]
    WrongTarget { found: Kind, channel: String },
    #[error("version {offered} is not newer than {installed}")]
    NotNewer { offered: Version, installed: Version },
    #[error("version {offered} is not the one that was picked to go back to")]
    NotThePickedVersion { offered: Version },
    #[error("this manifest is too old to trust")]
    Expired,
    #[error("the manifest is dated in the future; check this PC's clock")]
    FromTheFuture,
    #[error("{0:?} is not listed in the manifest")]
    UnknownFile(String),
    #[error("{0:?} is not the file that was signed")]
    WrongFile(String),
    #[error("a file couldn't be read: {0}")]
    Io(#[from] std::io::Error),
}

/// The public keys that may sign one kind of manifest.
#[derive(Debug)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    /// Takes base64 minisign keys. More than one is allowed so that a new key
    /// can be introduced before the old one retires.
    pub fn new<'a>(keys: impl IntoIterator<Item = &'a str>) -> Result<Self, UpdateError> {
        keys.into_iter()
            .map(|key| PublicKey::from_base64(key).map_err(|_| UpdateError::BadKey(key.to_owned())))
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

/// What this PC has now.
#[derive(Debug, Clone)]
pub struct Installed {
    pub kind: Kind,
    pub channel: String,
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// Take only something newer. The normal case, and the only one that may
    /// run without the person.
    Update,
    /// The person picked this older version under "Go back".
    GoBack(Version),
}

/// A manifest that passed every check. It can only be made by [`verify`].
#[derive(Debug)]
pub struct VerifiedManifest(Manifest);

/// Checks a manifest against its signature, this PC's version and the clock.
///
/// `now` is a parameter so that the caller decides which clock to trust.
pub fn verify(
    manifest: &[u8],
    signature: &str,
    keys: &TrustedKeys,
    installed: &Installed,
    intent: &Intent,
    now: OffsetDateTime,
) -> Result<VerifiedManifest, UpdateError> {
    if keys.0.is_empty() {
        return Err(UpdateError::NoTrustedKey);
    }
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(UpdateError::Malformed("it is too large".to_owned()));
    }
    // Nothing in the manifest is looked at before this point.
    let signature = Signature::decode(signature).map_err(|_| UpdateError::BadSignature)?;
    if !keys.0.iter().any(|key| key.verify(manifest, &signature, false).is_ok()) {
        return Err(UpdateError::BadSignature);
    }

    let manifest: Manifest =
        serde_json::from_slice(manifest).map_err(|e| UpdateError::Malformed(e.to_string()))?;
    if manifest.schema != SCHEMA {
        return Err(UpdateError::Malformed(format!("format {} is not known", manifest.schema)));
    }
    check_files(&manifest.files)?;

    if manifest.kind != installed.kind || manifest.channel != installed.channel {
        return Err(UpdateError::WrongTarget { found: manifest.kind, channel: manifest.channel });
    }
    match intent {
        Intent::Update => {
            if manifest.version <= installed.version {
                return Err(UpdateError::NotNewer {
                    offered: manifest.version,
                    installed: installed.version.clone(),
                });
            }
            if manifest.published_at > now + time::Duration::days(1) {
                return Err(UpdateError::FromTheFuture);
            }
            if manifest.expires_at <= now {
                return Err(UpdateError::Expired);
            }
        }
        // An older release has usually expired. The person asked for exactly
        // this version, so only the version has to match.
        Intent::GoBack(picked) => {
            if manifest.version != *picked {
                return Err(UpdateError::NotThePickedVersion { offered: manifest.version });
            }
        }
    }
    Ok(VerifiedManifest(manifest))
}

fn check_files(files: &[FileEntry]) -> Result<(), UpdateError> {
    let malformed = |why: &str| Err(UpdateError::Malformed(why.to_owned()));
    if files.is_empty() {
        return malformed("it lists no files");
    }
    let mut seen = HashSet::new();
    for file in files {
        if !is_plain_name(&file.name) {
            return malformed("a file name isn't a plain name");
        }
        // Windows treats names that differ only in case as the same file.
        if !seen.insert(file.name.to_ascii_lowercase()) {
            return malformed("a file is listed twice");
        }
        if file.sha256.len() != 64
            || !file.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return malformed("a hash isn't SHA-256");
        }
    }
    Ok(())
}

/// Letters, digits, `.`, `-` and `_`, so that a name can never point into
/// another folder.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

impl VerifiedManifest {
    pub fn manifest(&self) -> &Manifest {
        &self.0
    }

    /// Checks a downloaded file. Check the copy that will be used, in a folder
    /// other users can't write to, or it could be swapped afterwards.
    pub fn check_file(&self, name: &str, content: impl Read) -> Result<(), UpdateError> {
        let entry = self
            .0
            .files
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| UpdateError::UnknownFile(name.to_owned()))?;
        // One byte more than expected is enough to know it's the wrong file.
        let mut content = content.take(entry.size.saturating_add(1));
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        let mut size = 0u64;
        loop {
            let read = match content.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            hasher.update(&buffer[..read]);
            size += read as u64;
        }
        let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if size != entry.size || hash != entry.sha256 {
            return Err(UpdateError::WrongFile(name.to_owned()));
        }
        Ok(())
    }
}

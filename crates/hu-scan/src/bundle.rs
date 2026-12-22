//! The threat data: rules, fingerprints and lists, in one folder.
//!
//! The format is in `docs/formats/rule-bundle.md`. The files are compressed,
//! mostly so that no other antivirus takes our rules for the malware they
//! describe.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use hu_update::{Installed, Intent, Kind, TrustedKeys, UpdateError, VerifiedManifest, verify};
use semver::Version;
use time::OffsetDateTime;

use crate::hashes::{BadLine, HashSet};

pub const MANIFEST: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.json.minisig";
pub const RULES: &str = "rules.yar.z";
pub const HASHES: &str = "hashes.txt.z";
pub const NOTICE: &str = "NOTICE.txt";
/// Holds the version of a bundle that shipped with the app.
pub const VERSION: &str = "version.txt";

const MAX_FILE: u64 = 32 * 1024 * 1024;
/// A small file can unpack to gigabytes. Nothing we publish comes near this.
const MAX_UNPACKED: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error(transparent)]
    Refused(#[from] UpdateError),
    #[error("{name} can't be read: {source}")]
    Io { name: &'static str, source: io::Error },
    #[error("{0} is too large")]
    TooLarge(&'static str),
    #[error("{0} isn't text")]
    NotText(&'static str),
    #[error(transparent)]
    Hashes(#[from] BadLine),
    #[error("the bundle has no valid version")]
    NoVersion,
}

/// Threat data that is ready to use.
#[derive(Debug)]
pub struct Bundle {
    pub version: Version,
    /// Rule sources for the worker.
    pub rules: Vec<u8>,
    pub hashes: HashSet,
}

impl Bundle {
    /// Opens a downloaded bundle. It has to be signed, newer than what is
    /// installed (or exactly what the person picked), and complete.
    ///
    /// Every file is read once and checked in memory, so it can't be swapped
    /// between the check and its use.
    pub fn open_signed(
        folder: &Path,
        keys: &TrustedKeys,
        installed: &Installed,
        intent: &Intent,
        now: OffsetDateTime,
    ) -> Result<Self, BundleError> {
        if installed.kind != Kind::Rules {
            return Err(BundleError::NoVersion);
        }
        let manifest = read(folder, MANIFEST)?;
        let signature = text(SIGNATURE, read(folder, SIGNATURE)?)?;
        let manifest = verify(&manifest, &signature, keys, installed, intent, now)?;
        Self::assemble(folder, manifest.manifest().version.clone(), Some(&manifest))
    }

    /// Opens the bundle that was installed together with the app. It is as
    /// trustworthy as the program next to it, so it has no signature.
    pub fn open_shipped(folder: &Path) -> Result<Self, BundleError> {
        let version = text(VERSION, read(folder, VERSION)?)?;
        let version = version.trim().parse().map_err(|_| BundleError::NoVersion)?;
        Self::assemble(folder, version, None)
    }

    fn assemble(
        folder: &Path,
        version: Version,
        manifest: Option<&VerifiedManifest>,
    ) -> Result<Self, BundleError> {
        let load = |name: &'static str| -> Result<Vec<u8>, BundleError> {
            let packed = read(folder, name)?;
            if let Some(manifest) = manifest {
                manifest.check_file(name, packed.as_slice())?;
            }
            unpack(name, &packed)
        };
        let rules = load(RULES)?;
        let hashes = HashSet::parse(&text(HASHES, load(HASHES)?)?)?;
        Ok(Self { version, rules, hashes })
    }
}

fn read(folder: &Path, name: &'static str) -> Result<Vec<u8>, BundleError> {
    let file = File::open(folder.join(name)).map_err(|source| BundleError::Io { name, source })?;
    limited(name, file, MAX_FILE)
}

fn unpack(name: &'static str, packed: &[u8]) -> Result<Vec<u8>, BundleError> {
    limited(name, flate2::read::ZlibDecoder::new(packed), MAX_UNPACKED)
}

/// Compresses a file for a bundle.
pub fn pack(content: &[u8]) -> io::Result<Vec<u8>> {
    let mut packed = Vec::new();
    flate2::read::ZlibEncoder::new(content, flate2::Compression::best())
        .read_to_end(&mut packed)?;
    Ok(packed)
}

fn limited(name: &'static str, from: impl Read, limit: u64) -> Result<Vec<u8>, BundleError> {
    let mut content = Vec::new();
    from.take(limit + 1)
        .read_to_end(&mut content)
        .map_err(|source| BundleError::Io { name, source })?;
    if content.len() as u64 > limit { Err(BundleError::TooLarge(name)) } else { Ok(content) }
}

fn text(name: &'static str, bytes: Vec<u8>) -> Result<String, BundleError> {
    String::from_utf8(bytes).map_err(|_| BundleError::NotText(name))
}

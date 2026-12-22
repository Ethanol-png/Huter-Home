//! What one version of a backup holds.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Read, Write},
    time::{Duration, UNIX_EPOCH},
};

use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use hu_vault::VaultPath;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Result;

/// Far above any real list; stops a damaged one from filling memory.
const MAX_LIST: u64 = 2 * 1024 * 1024 * 1024;

/// SHA-256 of a file's content.
pub(crate) type Hash = [u8; 32];

/// A folder or file that is backed up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Source {
    /// Its name in the backup, such as `Documents`.
    pub name: VaultPath,
    /// Where it was on the PC.
    pub path: String,
}

/// Part of a file: `len` bytes at `at` in the piece with this position in
/// [`Version::pieces`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Part(pub u32, pub u64, pub u64);

/// When a file was last changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Modified {
    /// Nanoseconds since 1970.
    pub at: Option<u64>,
    /// Whether that was just before the backup. The file could then change
    /// again and keep the same time, because some drives only store times to
    /// two seconds. So the next backup compares the content.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
}

impl Modified {
    pub fn of(meta: &fs::Metadata) -> Self {
        let Ok(time) = meta.modified() else { return Self::default() };
        let at = time.duration_since(UNIX_EPOCH).ok();
        let at = at.and_then(|d| u64::try_from(d.as_nanos()).ok());
        let settled = time.elapsed().is_ok_and(|age| age > Duration::from_secs(4));
        Self { at, fresh: !settled }
    }

    /// Whether a file with these times certainly has the same content.
    pub fn proves_same(self, now: Self) -> bool {
        self.at.is_some() && self.at == now.at && !self.fresh
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub size: u64,
    /// Shows whether the file has changed, and is set again on restoring.
    pub modified: Modified,
    #[serde(with = "hex")]
    pub hash: Hash,
    pub parts: Vec<Part>,
}

/// The list of everything in one version.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Version {
    pub sources: Vec<Source>,
    pub pieces: Vec<String>,
    pub files: BTreeMap<VaultPath, Record>,
    pub folders: BTreeSet<VaultPath>,
    /// Where each piece is in `pieces`.
    #[serde(skip)]
    positions: HashMap<String, u32>,
}

impl Version {
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut out = DeflateEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut out, self).map_err(io::Error::from)?;
        Ok(out.finish()?)
    }

    pub fn from_reader(source: impl Read) -> io::Result<Self> {
        let list = DeflateDecoder::new(source).take(MAX_LIST);
        let mut version: Self = serde_json::from_reader(io::BufReader::new(list))?;
        let whole = version.files.values().all(|record| {
            record.parts.iter().map(|p| p.2).sum::<u64>() == record.size
                && record.parts.iter().all(|p| (p.0 as usize) < version.pieces.len())
        });
        if !whole {
            return Err(io::ErrorKind::InvalidData.into());
        }
        version.positions = (0..).zip(&version.pieces).map(|(at, id)| (id.clone(), at)).collect();
        Ok(version)
    }

    /// The position of a piece in this version, adding it if it's new.
    pub fn piece(&mut self, id: &str) -> u32 {
        if let Some(at) = self.positions.get(id) {
            return *at;
        }
        let at = u32::try_from(self.pieces.len()).expect("no drive holds four billion pieces");
        self.pieces.push(id.to_owned());
        self.positions.insert(id.to_owned(), at);
        at
    }

    /// The pieces that a file is in.
    pub fn pieces_of<'a>(&'a self, record: &'a Record) -> impl Iterator<Item = &'a str> {
        record.parts.iter().map(|part| self.pieces[part.0 as usize].as_str())
    }

    /// Takes over a file from another version, without storing it again.
    pub fn take(&mut self, path: VaultPath, record: &Record, from: &Self) {
        let mut record = record.clone();
        for part in &mut record.parts {
            part.0 = self.piece(&from.pieces[part.0 as usize]);
        }
        self.files.insert(path, record);
    }
}

/// The hash that empty files have.
pub(crate) fn hash_of_nothing() -> Hash {
    Sha256::digest([]).into()
}

/// Copies everything and returns the content's hash and size. `progress` gets
/// the number of bytes just copied, and returns `false` to stop.
pub(crate) fn copy_hashed(
    source: &mut impl Read,
    out: &mut impl Write,
    progress: &mut dyn FnMut(u64) -> bool,
) -> io::Result<(Hash, u64)> {
    let mut hash = Sha256::new();
    let mut size = 0;
    let mut buf = vec![0; 64 * 1024];
    loop {
        match source.read(&mut buf) {
            Ok(0) => return Ok((hash.finalize().into(), size)),
            Ok(n) => {
                hash.update(&buf[..n]);
                out.write_all(&buf[..n])?;
                size += n as u64;
                if !progress(n as u64) {
                    return Err(io::Error::other("stopped"));
                }
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
}

mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use super::Hash;

    pub fn serialize<S: Serializer>(hash: &Hash, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hash.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Hash, D::Error> {
        let text = String::deserialize(d)?;
        let bad = || D::Error::custom("a hash is 64 hex digits");
        if text.len() != 64 || !text.is_ascii() {
            return Err(bad());
        }
        let mut hash = [0; 32];
        for (i, byte) in hash.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
        }
        Ok(hash)
    }
}

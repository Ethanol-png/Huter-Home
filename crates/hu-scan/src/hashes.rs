//! Fingerprints of known bad files.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use crate::report::Kind;

pub type Sha = [u8; 32];

/// SHA-256 fingerprints, sorted, each with a name.
///
/// The text form has one entry per line: 64 hex digits, a space, `malware`,
/// `unwanted` or `test`, a space, and the name. Lines starting with `#` are
/// comments.
#[derive(Debug, Default)]
pub struct HashSet {
    entries: Vec<(Sha, u32)>,
    names: Vec<(Kind, String)>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {0} of the fingerprint list is damaged")]
pub struct BadLine(pub usize);

impl HashSet {
    pub fn parse(text: &str) -> Result<Self, BadLine> {
        let mut entries = Vec::new();
        let mut names: Vec<(Kind, String)> = Vec::new();
        let mut known = HashMap::new();
        for (index, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || BadLine(index + 1);
            let mut parts = line.splitn(3, ' ');
            let hash = parts.next().and_then(from_hex).ok_or_else(bad)?;
            let kind = match parts.next() {
                Some("malware") => Kind::Malware,
                Some("unwanted") => Kind::Unwanted,
                Some("test") => Kind::Test,
                _ => return Err(bad()),
            };
            let name = parts.next().filter(|name| !name.trim().is_empty()).ok_or_else(bad)?;
            let next = u32::try_from(names.len()).map_err(|_| bad())?;
            let name = *known.entry((kind, name)).or_insert_with(|| {
                names.push((kind, name.to_owned()));
                next
            });
            entries.push((hash, name));
        }
        entries.sort_unstable();
        entries.dedup_by_key(|entry| entry.0);
        Ok(Self { entries, names })
    }

    pub fn find(&self, sha: &Sha) -> Option<(Kind, &str)> {
        let at = self.entries.binary_search_by_key(&sha, |entry| &entry.0).ok()?;
        let (kind, name) = self.names.get(self.entries[at].1 as usize)?;
        Some((*kind, name))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub fn sha256(bytes: &[u8]) -> Sha {
    Sha256::digest(bytes).into()
}

pub fn to_hex(sha: &Sha) -> String {
    use std::fmt::Write as _;
    sha.iter().fold(String::with_capacity(64), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

pub fn from_hex(text: &str) -> Option<Sha> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut sha = [0; 32];
    for (byte, pair) in sha.iter_mut().zip(text.as_bytes().chunks(2)) {
        let digit = |c: u8| (c as char).to_digit(16);
        *byte = (digit(pair[0])? * 16 + digit(pair[1])?) as u8;
    }
    Some(sha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_is_listed_and_nothing_else() {
        let sha = sha256(b"bad");
        let list = format!("# made up\n{} malware Example One\n", to_hex(&sha));
        let set = HashSet::parse(&list).unwrap();
        assert_eq!(set.find(&sha), Some((Kind::Malware, "Example One")));
        assert_eq!(set.find(&sha256(b"good")), None);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn a_damaged_list_is_refused() {
        let sha = to_hex(&sha256(b"bad"));
        for list in [
            format!("{sha} malware"),
            format!("{sha} something Name"),
            format!("{} malware Name", &sha[..62]),
            "é".repeat(32),
        ] {
            assert_eq!(HashSet::parse(&list).unwrap_err(), BadLine(1), "{list}");
        }
    }
}

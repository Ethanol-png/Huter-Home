//! Names inside a vault.
//!
//! A vault may come from a stranger, so the names in it can't be trusted: a
//! file called `..\..\Startup\evil.exe` must never land outside the folder
//! the user picked.

use std::{fmt, path::PathBuf};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::{Result, VaultError};

const MAX_PART: usize = 255;
const MAX_WHOLE: usize = 4096;

/// A checked, `/`-separated name inside a vault, such as `Photos/2026/cat.jpg`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VaultPath(String);

impl VaultPath {
    /// Checks a name. Refuses empty parts, `.`, `..`, backslashes and control
    /// characters, and stores accented letters one consistent way (NFC).
    pub fn new(text: &str) -> Result<Self> {
        let text: String = text.nfc().collect();
        let fine = !text.is_empty()
            && text.len() <= MAX_WHOLE
            && text.split('/').all(|part| {
                !part.is_empty()
                    && part.len() <= MAX_PART
                    && part != "."
                    && part != ".."
                    && !part.contains(|c: char| c == '\\' || c.is_control())
            });
        if fine { Ok(Self(text)) } else { Err(VaultError::BadName) }
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last part, without folders.
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// This name inside a folder.
    pub fn inside(&self, folder: &VaultPath) -> Result<Self> {
        Self::new(&format!("{folder}/{self}"))
    }

    /// Whether this is `folder` or something in it.
    pub fn is_within(&self, folder: &VaultPath) -> bool {
        self.0
            .strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// The relative path to use when copying the file out onto this PC.
    pub fn to_local(&self) -> PathBuf {
        self.0
            .split('/')
            .map(|part| if cfg!(windows) { windows_safe(part) } else { part.to_owned() })
            .collect()
    }
}

impl fmt::Display for VaultPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for VaultPath {
    type Error = VaultError;
    fn try_from(text: String) -> Result<Self> {
        Self::new(&text)
    }
}

impl From<VaultPath> for String {
    fn from(path: VaultPath) -> Self {
        path.0
    }
}

/// Windows gives special meaning to some names: `C:x` is another drive,
/// `a:b` a hidden stream, `CON` a device, and trailing dots vanish.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_safe(part: &str) -> String {
    let mut safe: String =
        part.chars().map(|c| if "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    if safe.ends_with(['.', ' ']) {
        safe.pop();
        safe.push('_');
    }
    let stem = safe.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|n| {
            let mut chars = n.chars();
            matches!(chars.next(), Some('0'..='9' | '¹' | '²' | '³')) && chars.next().is_none()
        })
    };
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || numbered("COM")
        || numbered("LPT")
    {
        safe.insert(0, '_');
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_names_that_could_escape() {
        for bad in [
            "",
            "/",
            "/etc/passwd",
            "..",
            "../x",
            "a/../../x",
            "a//b",
            "a/",
            ".",
            "a/./b",
            "..\\x",
            "C:\\x",
            "a\\b",
            "a\0b",
            "a\nb",
        ] {
            assert!(VaultPath::new(bad).is_err(), "{bad:?}");
        }
        for fine in ["a", "a/b.txt", "...", "..a", "Hüter: notes?.txt", "日本/写真.jpg"] {
            assert!(VaultPath::new(fine).is_ok(), "{fine:?}");
        }
        assert!(serde_json::from_str::<VaultPath>("\"../x\"").is_err());
    }

    #[test]
    fn windows_names_are_defused() {
        for (raw, safe) in [
            ("C:evil.exe", "C_evil.exe"),
            ("notes.txt:hidden", "notes.txt_hidden"),
            ("CON", "_CON"),
            ("con.txt", "_con.txt"),
            ("nul .txt", "_nul .txt"),
            ("LPT1.log", "_LPT1.log"),
            ("COM¹", "_COM¹"),
            ("COM10", "COM10"),
            ("console.txt", "console.txt"),
            ("dots...", "dots.._"),
            ("space ", "space_"),
            ("fine.txt", "fine.txt"),
        ] {
            assert_eq!(windows_safe(raw), safe);
        }
    }

    #[test]
    fn accents_are_stored_one_way() {
        assert_eq!(VaultPath::new("u\u{308}").unwrap(), VaultPath::new("ü").unwrap());
    }

    #[test]
    fn folder_membership_respects_part_boundaries() {
        let p = |s| VaultPath::new(s).unwrap();
        assert!(p("a/b").is_within(&p("a")));
        assert!(p("a").is_within(&p("a")));
        assert!(!p("ab/c").is_within(&p("a")));
    }
}

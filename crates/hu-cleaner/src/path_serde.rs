//! Paths in JSON.
//!
//! File names on Windows can hold unpaired surrogates and on Unix any bytes.
//! The holding area must be able to put such a file back, so its manifest
//! stores the exact name; screens get a readable version.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Text(String),
    Units { units: Vec<u16> },
    Bytes { bytes: Vec<u8> },
}

/// Exact form, for files Hüter reads back.
pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    match path.to_str() {
        Some(text) => Stored::Text(text.to_owned()),
        None => raw(path),
    }
    .serialize(serializer)
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
    from_stored(Stored::deserialize(deserializer)?).ok_or_else(|| {
        serde::de::Error::custom("this file name was written on another operating system")
    })
}

/// Readable form, for screens and reports.
pub fn display<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&readable(path))
}

/// The path as people know it: no `\\?\` prefix.
pub fn readable(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

#[cfg(windows)]
fn raw(path: &Path) -> Stored {
    use std::os::windows::ffi::OsStrExt;
    Stored::Units { units: path.as_os_str().encode_wide().collect() }
}

#[cfg(unix)]
fn raw(path: &Path) -> Stored {
    use std::os::unix::ffi::OsStrExt;
    Stored::Bytes { bytes: path.as_os_str().as_bytes().to_vec() }
}

fn from_stored(stored: Stored) -> Option<PathBuf> {
    let name: OsString = match stored {
        Stored::Text(text) => text.into(),
        #[cfg(windows)]
        Stored::Units { units } => {
            use std::os::windows::ffi::OsStringExt;
            OsString::from_wide(&units)
        }
        #[cfg(unix)]
        Stored::Bytes { bytes } => {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(bytes)
        }
        #[allow(unreachable_patterns)]
        _ => return None,
    };
    Some(name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Holder(#[serde(with = "super")] PathBuf);

    fn round_trip(path: PathBuf) {
        let json = serde_json::to_string(&Holder(path.clone())).unwrap();
        assert_eq!(serde_json::from_str::<Holder>(&json).unwrap(), Holder(path));
    }

    #[test]
    fn ordinary_names_are_plain_text() {
        let json = serde_json::to_string(&Holder("C:/Übung/a.tmp".into())).unwrap();
        assert_eq!(json, "\"C:/Übung/a.tmp\"");
        round_trip("C:/Übung/a.tmp".into());
    }

    #[cfg(unix)]
    #[test]
    fn names_that_are_not_text_survive() {
        use std::os::unix::ffi::OsStringExt;
        round_trip(OsString::from_vec(vec![b'a', 0xff, b'b']).into());
    }

    #[cfg(windows)]
    #[test]
    fn names_that_are_not_text_survive() {
        use std::os::windows::ffi::OsStringExt;
        round_trip(OsString::from_wide(&[0x61, 0xd800, 0x62]).into());
    }

    #[test]
    fn screens_do_not_see_the_long_path_prefix() {
        assert_eq!(readable(Path::new(r"\\?\C:\a.tmp")), r"C:\a.tmp");
        assert_eq!(readable(Path::new(r"\\?\UNC\nas\a.tmp")), r"\\nas\a.tmp");
        assert_eq!(readable(Path::new(r"C:\a.tmp")), r"C:\a.tmp");
    }
}

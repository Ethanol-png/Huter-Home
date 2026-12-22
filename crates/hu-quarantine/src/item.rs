use std::ffi::OsString;
use std::path::{Path, PathBuf};

use hu_scan::Detection;
use hu_scan::report::path_text;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::OffsetDateTime;

use crate::ItemId;

/// A file in quarantine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub version: u32,
    pub id: ItemId,
    /// Where it was, exactly, even if the name isn't valid text.
    #[serde(serialize_with = "write_path", deserialize_with = "read_path")]
    pub path: PathBuf,
    pub bytes: u64,
    /// Lower-case hex.
    pub sha256: String,
    pub detections: Vec<Detection>,
    #[serde(with = "time::serde::rfc3339")]
    pub since: OffsetDateTime,
}

impl Item {
    pub fn path_text(&self) -> String {
        path_text(&self.path)
    }
}

/// Where an item's file is, worked out from the disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "QuarantineState"))]
pub enum State {
    Held,
    /// The encrypted copy is there, but the file is also still in its old
    /// place, because something interrupted the move or keeps it open.
    StillThere,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Text(String),
    /// Windows names can hold broken UTF-16.
    Units {
        units: Vec<u16>,
    },
    /// Unix names can hold any bytes.
    Bytes {
        bytes: Vec<u8>,
    },
}

fn write_path<S: Serializer>(path: &Path, to: S) -> Result<S::Ok, S::Error> {
    path.to_str().map_or_else(|| raw(path), |text| Stored::Text(text.to_owned())).serialize(to)
}

fn read_path<'de, D: Deserializer<'de>>(from: D) -> Result<PathBuf, D::Error> {
    let name: OsString = match Stored::deserialize(from)? {
        Stored::Text(text) => text.into(),
        #[cfg(windows)]
        Stored::Units { units } => std::os::windows::ffi::OsStringExt::from_wide(&units),
        #[cfg(unix)]
        Stored::Bytes { bytes } => std::os::unix::ffi::OsStringExt::from_vec(bytes),
        _ => return Err(serde::de::Error::custom("this path is from another operating system")),
    };
    Ok(name.into())
}

#[cfg(windows)]
fn raw(path: &Path) -> Stored {
    use std::os::windows::ffi::OsStrExt as _;
    Stored::Units { units: path.as_os_str().encode_wide().collect() }
}

#[cfg(unix)]
fn raw(path: &Path) -> Stored {
    use std::os::unix::ffi::OsStrExt as _;
    Stored::Bytes { bytes: path.as_os_str().as_bytes().to_vec() }
}

//! Reads the label that OpenWrt glues to the end of a firmware image.
//!
//! The label is a small JSON text followed by a 16-byte trailer. It names the
//! boards the image is for. See `fwtool` in the OpenWrt sources.

use serde::Deserialize;

const MAGIC: u32 = 0x4657_7830; // "FWx0"
const TRAILER: usize = 16;
const HEADER: usize = 8;
const KIND_SIGNATURE: u8 = 0;
const KIND_INFO: u8 = 1;
/// Signature first, then the info block. Nobody stacks more than a few.
const MAX_BLOCKS: usize = 4;
/// The label sits in the last part of the file.
pub const TAIL: u64 = 128 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MetadataError {
    #[error("the image has no label saying which router it is for")]
    Missing,
    #[error("the label on the image can't be read")]
    Unreadable,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Metadata {
    #[serde(default = "first_compat")]
    pub compat_version: String,
    #[serde(default)]
    pub compat_message: Option<String>,
    #[serde(default)]
    supported_devices: Vec<String>,
    #[serde(default)]
    new_supported_devices: Vec<String>,
    pub version: Version,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub dist: String,
    pub version: String,
    pub target: String,
    #[serde(default)]
    pub board: String,
}

fn first_compat() -> String {
    "1.0".to_owned()
}

impl Metadata {
    /// Reads the label from the end of an image. `tail` is the last part of
    /// the file, or all of it.
    pub fn from_tail(tail: &[u8]) -> Result<Self, MetadataError> {
        let mut rest = tail;
        for _ in 0..MAX_BLOCKS {
            let Some((before, trailer)) = rest.split_last_chunk::<TRAILER>() else {
                return Err(MetadataError::Missing);
            };
            let word = |at: usize| {
                u32::from_be_bytes([trailer[at], trailer[at + 1], trailer[at + 2], trailer[at + 3]])
            };
            if word(0) != MAGIC {
                return Err(MetadataError::Missing);
            }
            let kind = trailer[8];
            // The size counts the trailer too.
            let size = (word(12) as usize).checked_sub(TRAILER).ok_or(MetadataError::Unreadable)?;
            let start = before.len().checked_sub(size).ok_or(MetadataError::Unreadable)?;
            let (image, block) = before.split_at(start);
            match kind {
                KIND_INFO => {
                    let text = block.get(HEADER..).ok_or(MetadataError::Unreadable)?;
                    return serde_json::from_slice(text).map_err(|_| MetadataError::Unreadable);
                }
                KIND_SIGNATURE => rest = image,
                _ => return Err(MetadataError::Unreadable),
            }
        }
        Err(MetadataError::Unreadable)
    }

    /// The board names this image may be installed on.
    ///
    /// Newer images with a changed layout put a warning text in the old field
    /// and the real names in the new one.
    pub fn boards(&self) -> &[String] {
        if self.compat_version == "1.0" {
            &self.supported_devices
        } else {
            &self.new_supported_devices
        }
    }

    pub fn fits(&self, board: &str) -> bool {
        self.boards().iter().any(|b| b == board)
    }

    /// The first number changes when a router can't take the image from its
    /// own update page at all.
    pub fn major(&self) -> &str {
        self.compat_version.split('.').next().unwrap_or("1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with OpenWrt's own fwtool.
    const SMALL: &[u8] = include_bytes!("../../tests/data/fwtool-labelled.bin");

    #[test]
    fn reads_a_label_written_by_fwtool() {
        let label = Metadata::from_tail(SMALL).unwrap();
        assert_eq!(label.boards(), ["tplink,archer-c7-v2", "archer-c7"]);
        assert_eq!(label.version.target, "ath79/generic");
        assert!(label.fits("tplink,archer-c7-v2"));
        assert!(!label.fits("tplink,archer-c7-v5"));
    }

    #[test]
    fn skips_the_warning_text_of_a_changed_layout() {
        let label: Metadata = serde_json::from_str(
            r#"{"compat_version":"2.0","supported_devices":["x,y - Image version mismatch"],
                "new_supported_devices":["x,y"],
                "version":{"dist":"OpenWrt","version":"25.12.7","target":"a/b"}}"#,
        )
        .unwrap();
        assert_eq!(label.boards(), ["x,y"]);
        assert_eq!(label.major(), "2");
    }

    #[test]
    fn never_panics_on_damaged_files() {
        for cut in 0..SMALL.len() {
            let _ = Metadata::from_tail(&SMALL[cut..]);
            let _ = Metadata::from_tail(&SMALL[..cut]);
        }
        for at in SMALL.len() - 64..SMALL.len() {
            for bit in 0..8 {
                let mut bad = SMALL.to_vec();
                bad[at] ^= 1 << bit;
                let _ = Metadata::from_tail(&bad);
            }
        }
        assert_eq!(Metadata::from_tail(&[0; 64]).unwrap_err(), MetadataError::Missing);
    }
}

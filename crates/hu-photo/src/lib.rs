//! Takes the details out of pictures.
//!
//! A picture file holds the picture and, around it, notes about it: where and
//! when it was taken, with what, sometimes a small copy from before it was
//! cropped. [`clean`] keeps what is needed to show the picture and drops the
//! rest. It never decodes the picture itself.

mod exif;
mod jpeg;
mod png;
mod save;
mod webp;

use std::collections::BTreeSet;

use serde::Serialize;

pub use save::{Item, Preview, Progress, Report, look, save_copies};

/// A kind of detail that was found. Never the detail itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Detail {
    Location,
    Camera,
    Taken,
    Software,
    /// Captions, comments, author names and other words.
    Text,
    /// A small copy of the picture, which may show what was cropped away.
    Preview,
    /// Another picture or a video stored behind the picture.
    Attached,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PhotoError {
    #[error("Hüter can only clean JPEG, PNG and WebP pictures")]
    NotAPicture,
    #[error("Hüter can't clean {0} pictures yet")]
    Unsupported(&'static str),
    #[error("the file is damaged or cut off")]
    Damaged,
}

/// A picture without its details, and what kinds were taken out.
#[derive(Debug)]
pub struct Cleaned {
    pub bytes: Vec<u8>,
    pub removed: BTreeSet<Detail>,
}

/// Cleans a picture in memory. The format is told by the content, not the name.
pub fn clean(data: &[u8]) -> Result<Cleaned, PhotoError> {
    match data {
        [0xFF, 0xD8, ..] => jpeg::clean(data),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => png::clean(data),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => webp::clean(data),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Err(PhotoError::Unsupported("HEIC or AVIF")),
        [b'G', b'I', b'F', b'8', ..] => Err(PhotoError::Unsupported("GIF")),
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => {
            Err(PhotoError::Unsupported("TIFF or RAW"))
        }
        _ => Err(PhotoError::NotAPicture),
    }
}

/// Whether there is anything but zero padding.
fn has_content(rest: &[u8]) -> bool {
    rest.iter().any(|&byte| byte != 0)
}

/// What XMP text gives away.
fn xmp_details(xmp: &[u8], found: &mut BTreeSet<Detail>) {
    found.insert(Detail::Text);
    if xmp.windows(3).any(|part| part == b"GPS") {
        found.insert(Detail::Location);
    }
}

//! Just enough of Exif to say what a block gives away, and which way up the
//! picture goes. The block itself is never copied.

use std::collections::BTreeSet;

use crate::Detail;

const ORIENTATION: u16 = 0x0112;

/// Reads a block that starts with the TIFF header. Returns the orientation, if
/// the picture has to be turned or mirrored.
pub(crate) fn read(tiff: &[u8], found: &mut BTreeSet<Detail>) -> Option<u16> {
    let big = match tiff.get(..4) {
        Some([b'M', b'M', 0, 42]) => true,
        Some([b'I', b'I', 42, 0]) => false,
        _ => {
            found.insert(Detail::Other);
            return None;
        }
    };
    let block = Block { data: tiff, big };
    let mut orientation = None;
    let Some(first) = block.long(4) else {
        found.insert(Detail::Other);
        return None;
    };
    let Some(next) = block.directory(first, |tag, entry| match tag {
        ORIENTATION => orientation = block.short(entry + 8).filter(|turn| (2..=8).contains(turn)),
        0x8825 => _ = found.insert(Detail::Location),
        0x010F | 0x0110 => _ = found.insert(Detail::Camera),
        0x0132 => _ = found.insert(Detail::Taken),
        0x0131 => _ = found.insert(Detail::Software),
        0x010E | 0x013B | 0x8298 | 0x9C9B..=0x9C9F => _ = found.insert(Detail::Text),
        // Resolution and layout say nothing about anybody.
        0x011A | 0x011B | 0x0128 | 0x0213 => {}
        0x8769 => {
            let inner = block.long(entry + 8).and_then(|at| {
                block.directory(at, |tag, _| {
                    let detail = match tag {
                        0x9003 | 0x9004 => Detail::Taken,
                        0x927C | 0xA430..=0xA435 => Detail::Camera,
                        _ => Detail::Other,
                    };
                    found.insert(detail);
                })
            });
            if inner.is_none() {
                found.insert(Detail::Other);
            }
        }
        _ => _ = found.insert(Detail::Other),
    }) else {
        found.insert(Detail::Other);
        return orientation;
    };
    // A second directory describes the small preview picture.
    if next != 0 {
        found.insert(Detail::Preview);
    }
    orientation
}

/// A block that says which way up, and nothing else.
pub(crate) fn only_orientation(orientation: u16) -> Vec<u8> {
    let mut block = vec![b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1];
    block.extend(ORIENTATION.to_be_bytes());
    block.extend([0, 3, 0, 0, 0, 1]);
    block.extend(orientation.to_be_bytes());
    block.extend([0; 6]);
    block
}

struct Block<'a> {
    data: &'a [u8],
    big: bool,
}

impl Block<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.data.get(at..)?.first_chunk().copied()
    }

    fn short(&self, at: usize) -> Option<u16> {
        let bytes = self.bytes(at)?;
        Some(if self.big { u16::from_be_bytes(bytes) } else { u16::from_le_bytes(bytes) })
    }

    fn long(&self, at: usize) -> Option<usize> {
        let bytes = self.bytes(at)?;
        let long = if self.big { u32::from_be_bytes(bytes) } else { u32::from_le_bytes(bytes) };
        usize::try_from(long).ok()
    }

    /// Calls `entry` with each tag and where its entry starts, and returns
    /// where the next directory is.
    fn directory(&self, at: usize, mut entry: impl FnMut(u16, usize)) -> Option<usize> {
        let count = usize::from(self.short(at)?);
        for index in 0..count {
            let start = at.checked_add(2 + index * 12)?;
            entry(self.short(start)?, start);
        }
        // Some cameras leave the pointer to the next directory out.
        Some(self.long(at.checked_add(2 + count * 12)?).unwrap_or(0))
    }
}

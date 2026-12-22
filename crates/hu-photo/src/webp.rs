use std::collections::BTreeSet;

use crate::{Cleaned, Detail, PhotoError, exif, has_content, xmp_details};

/// Bits in the first byte of `VP8X` that promise a block of Exif or XMP.
const HAS_EXIF: u8 = 0x08;
const HAS_XMP: u8 = 0x04;
/// What an animation frame starts with, before its own chunks.
const FRAME_HEADER: usize = 16;

pub(crate) fn clean(data: &[u8]) -> Result<Cleaned, PhotoError> {
    let mut found = BTreeSet::new();
    let size = data.get(4..).and_then(<[u8]>::first_chunk).map(|&b| u32::from_le_bytes(b));
    let end = usize::try_from(size.ok_or(PhotoError::Damaged)?).ok().and_then(|s| s.checked_add(8));
    let inside = end.and_then(|end| data.get(12..end)).ok_or(PhotoError::Damaged)?;

    let mut kept = Vec::new();
    let mut extended = None;
    let mut orientation = None;
    let mut pictured = false;
    for chunk in chunks(inside) {
        let (name, content) = chunk?;
        match &name {
            b"VP8X" if !content.is_empty() && extended.is_none() => {
                extended = Some(kept.len() + 8);
                write(&mut kept, &name, content)?;
            }
            b"VP8 " | b"VP8L" => {
                pictured = true;
                write(&mut kept, &name, content)?;
            }
            b"ALPH" | b"ANIM" | b"ICCP" => write(&mut kept, &name, content)?,
            b"ANMF" => {
                pictured = true;
                write(&mut kept, &name, &frame(content, &mut found)?)?;
            }
            b"EXIF" => {
                let tiff = content.strip_prefix(b"Exif\0\0").unwrap_or(content);
                let turn = exif::read(tiff, &mut found);
                orientation = orientation.or(turn);
            }
            b"XMP " => xmp_details(content, &mut found),
            _ => _ = found.insert(Detail::Other),
        }
    }
    if !pictured {
        return Err(PhotoError::Damaged);
    }
    if end.is_some_and(|end| has_content(&data[end..])) {
        found.insert(Detail::Attached);
    }
    // Only the extended form has room for Exif.
    if let Some(flags) = extended {
        kept[flags] &= !(HAS_EXIF | HAS_XMP);
        if let Some(turn) = orientation {
            kept[flags] |= HAS_EXIF;
            write(&mut kept, b"EXIF", &exif::only_orientation(turn))?;
        }
    }

    let mut bytes = b"RIFF".to_vec();
    let size = u32::try_from(kept.len() + 4).map_err(|_| PhotoError::Damaged)?;
    bytes.extend(size.to_le_bytes());
    bytes.extend(b"WEBP");
    bytes.append(&mut kept);
    Ok(Cleaned { bytes, removed: found })
}

/// An animation frame with only its picture.
fn frame(content: &[u8], found: &mut BTreeSet<Detail>) -> Result<Vec<u8>, PhotoError> {
    let mut kept = content.get(..FRAME_HEADER).ok_or(PhotoError::Damaged)?.to_vec();
    for chunk in chunks(&content[FRAME_HEADER..]) {
        let (name, content) = chunk?;
        match &name {
            b"VP8 " | b"VP8L" | b"ALPH" => write(&mut kept, &name, content)?,
            _ => _ = found.insert(Detail::Other),
        }
    }
    Ok(kept)
}

type Chunk<'a> = Result<([u8; 4], &'a [u8]), PhotoError>;

/// A name, a length, the content, and a zero byte after an odd length.
fn chunks(mut data: &[u8]) -> impl Iterator<Item = Chunk<'_>> {
    std::iter::from_fn(move || {
        if data.is_empty() {
            return None;
        }
        let next = (|| {
            let &[a, b, c, d, e, f, g, h] = data.first_chunk()?;
            let length = usize::try_from(u32::from_le_bytes([e, f, g, h])).ok()?;
            let content = data.get(8..length.checked_add(8)?)?;
            let used = (8 + length + length % 2).min(data.len());
            Some((([a, b, c, d], content), used))
        })();
        let Some((chunk, used)) = next else {
            data = &[];
            return Some(Err(PhotoError::Damaged));
        };
        data = &data[used..];
        Some(Ok(chunk))
    })
}

fn write(out: &mut Vec<u8>, name: &[u8; 4], content: &[u8]) -> Result<(), PhotoError> {
    let length = u32::try_from(content.len()).map_err(|_| PhotoError::Damaged)?;
    out.extend(name);
    out.extend(length.to_le_bytes());
    out.extend_from_slice(content);
    if content.len() % 2 == 1 {
        out.push(0);
    }
    Ok(())
}

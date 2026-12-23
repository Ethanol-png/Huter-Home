use std::collections::BTreeSet;

use crate::{Cleaned, Detail, PhotoError, exif, has_content, xmp_details};

const END: u8 = 0xD9;
const SCAN: u8 = 0xDA;
const APP0: u8 = 0xE0;
const APP1: u8 = 0xE1;
const APP2: u8 = 0xE2;
const APP13: u8 = 0xED;
const APP14: u8 = 0xEE;
const COMMENT: u8 = 0xFE;

pub(crate) fn clean(data: &[u8]) -> Result<Cleaned, PhotoError> {
    let mut found = BTreeSet::new();
    let mut orientation = None;
    // The JFIF header has to stay first, so it is kept apart.
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut scans = 0;
    let mut at = 2;
    loop {
        if data.get(at) != Some(&0xFF) {
            return Err(PhotoError::Damaged);
        }
        while data.get(at) == Some(&0xFF) {
            at += 1;
        }
        let marker = *data.get(at).ok_or(PhotoError::Damaged)?;
        at += 1;
        if marker == END {
            break;
        }
        // Markers that have no length don't belong between segments.
        if matches!(marker, 0x00 | 0x01 | 0xD0..=0xD8) {
            return Err(PhotoError::Damaged);
        }
        let length = data.get(at..).and_then(<[u8]>::first_chunk).map(|&b| u16::from_be_bytes(b));
        let length = usize::from(length.ok_or(PhotoError::Damaged)?);
        if length < 2 {
            return Err(PhotoError::Damaged);
        }
        let payload = data.get(at + 2..at + length).ok_or(PhotoError::Damaged)?;
        at += length;
        match marker {
            APP0 if payload.starts_with(b"JFIF\0") => {
                let start = payload.get(..12).ok_or(PhotoError::Damaged)?;
                if payload.get(12..14).is_some_and(|size| size != [0, 0]) {
                    found.insert(Detail::Preview);
                }
                if header.is_empty() {
                    let mut rebuilt = start.to_vec();
                    rebuilt.extend([0, 0]);
                    segment(&mut header, APP0, &rebuilt);
                }
            }
            APP0 if payload.starts_with(b"JFXX\0") => _ = found.insert(Detail::Preview),
            APP1 => {
                if let Some(tiff) = payload.strip_prefix(b"Exif\0\0") {
                    let turn = exif::read(tiff, &mut found);
                    orientation = orientation.or(turn);
                } else if payload.starts_with(b"http://ns.adobe.com/") {
                    xmp_details(payload, &mut found);
                } else {
                    found.insert(Detail::Other);
                }
            }
            APP2 if payload.starts_with(b"ICC_PROFILE\0") => segment(&mut body, APP2, payload),
            APP2 if payload.starts_with(b"MPF\0") => _ = found.insert(Detail::Attached),
            // Says how the colours are stored.
            APP14 if payload.starts_with(b"Adobe") && payload.len() >= 12 => {
                segment(&mut body, APP14, &payload[..12]);
            }
            APP13 | COMMENT => _ = found.insert(Detail::Text),
            APP0..=0xEF => _ = found.insert(Detail::Other),
            SCAN => {
                segment(&mut body, SCAN, payload);
                let length = scan_length(&data[at..]).ok_or(PhotoError::Damaged)?;
                body.extend_from_slice(&data[at..at + length]);
                at += length;
                scans += 1;
            }
            // Frames, tables and what else the picture is made of.
            0xC0..=0xCF | 0xDB..=0xDF => segment(&mut body, marker, payload),
            _ => return Err(PhotoError::Damaged),
        }
    }
    if scans == 0 {
        return Err(PhotoError::Damaged);
    }
    // Whatever follows the picture: a second picture, a video, a phone's notes.
    if has_content(&data[at..]) {
        found.insert(Detail::Attached);
    }

    let mut bytes = vec![0xFF, 0xD8];
    bytes.append(&mut header);
    if let Some(turn) = orientation {
        let mut payload = b"Exif\0\0".to_vec();
        payload.extend(exif::only_orientation(turn));
        segment(&mut bytes, APP1, &payload);
    }
    bytes.append(&mut body);
    bytes.extend([0xFF, END]);
    Ok(Cleaned { bytes, removed: found })
}

/// `payload` came out of a segment or is shorter than one, so its length fits.
fn segment(out: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    out.extend([0xFF, marker]);
    let length = u16::try_from(payload.len() + 2).unwrap_or(u16::MAX);
    out.extend(length.to_be_bytes());
    out.extend_from_slice(payload);
}

/// How long the compressed data after a scan header is: up to the next marker
/// that isn't part of it.
fn scan_length(data: &[u8]) -> Option<usize> {
    let mut pairs = data.windows(2).enumerate();
    pairs
        .find(|(_, pair)| pair[0] == 0xFF && !matches!(pair[1], 0x00 | 0xD0..=0xD7 | 0xFF))
        .map(|(at, _)| at)
}

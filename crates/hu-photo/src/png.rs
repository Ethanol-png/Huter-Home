use std::collections::BTreeSet;

use crate::{Cleaned, Detail, PhotoError, exif, has_content, xmp_details};

const SIGNATURE: usize = 8;

/// What is needed to show a picture, still or moving.
const KEEP: [&[u8; 4]; 20] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB",
    b"cICP", b"mDCV", b"cLLI", b"bKGD", b"hIST", b"pHYs", b"sPLT", b"acTL", b"fcTL", b"fdAT",
];

pub(crate) fn clean(data: &[u8]) -> Result<Cleaned, PhotoError> {
    let mut found = BTreeSet::new();
    let mut orientation = None;
    let mut chunks: Vec<&[u8]> = Vec::new();
    let mut at = SIGNATURE;
    let mut pictured = false;
    loop {
        let head: &[u8; 8] =
            data.get(at..).and_then(<[u8]>::first_chunk).ok_or(PhotoError::Damaged)?;
        let [a, b, c, d, name @ ..] = *head;
        let length =
            usize::try_from(u32::from_be_bytes([a, b, c, d])).map_err(|_| PhotoError::Damaged)?;
        // Length, name, content and checksum.
        let end = at.checked_add(length).and_then(|end| end.checked_add(12));
        let whole = end.and_then(|end| data.get(at..end)).ok_or(PhotoError::Damaged)?;
        at += whole.len();
        let content = &whole[8..8 + length];
        if chunks.is_empty() && &name != b"IHDR" {
            return Err(PhotoError::Damaged);
        }
        if KEEP.contains(&&name) {
            pictured |= &name == b"IDAT";
            chunks.push(whole);
        } else {
            match &name {
                b"eXIf" => {
                    let turn = exif::read(content, &mut found);
                    orientation = orientation.or(turn);
                }
                b"iTXt" if content.starts_with(b"XML:com.adobe.xmp\0") => {
                    xmp_details(content, &mut found);
                }
                b"tEXt" | b"zTXt" | b"iTXt" => _ = found.insert(Detail::Text),
                b"tIME" => _ = found.insert(Detail::Taken),
                // A capital first letter means the picture needs it.
                _ if name[0].is_ascii_uppercase() => return Err(PhotoError::Damaged),
                _ => _ = found.insert(Detail::Other),
            }
        }
        if &name == b"IEND" {
            break;
        }
    }
    if !pictured {
        return Err(PhotoError::Damaged);
    }
    if has_content(&data[at..]) {
        found.insert(Detail::Attached);
    }

    let mut bytes = data[..SIGNATURE].to_vec();
    for (index, chunk) in chunks.into_iter().enumerate() {
        bytes.extend_from_slice(chunk);
        if index == 0
            && let Some(turn) = orientation
        {
            let mut named = b"eXIf".to_vec();
            named.extend(exif::only_orientation(turn));
            let length = u32::try_from(named.len() - 4).map_err(|_| PhotoError::Damaged)?;
            bytes.extend(length.to_be_bytes());
            bytes.extend_from_slice(&named);
            bytes.extend(crc32fast::hash(&named).to_be_bytes());
        }
    }
    Ok(Cleaned { bytes, removed: found })
}

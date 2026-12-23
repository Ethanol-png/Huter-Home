//! Pictures made here, with a marker hidden in every place details can be.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

use std::collections::BTreeSet;
use std::fs;

use hu_photo::{Detail, PhotoError, clean, look, save_copies};

const SECRET: &[u8] = b"SECRET-52.5200N";

fn holds_secret(data: &[u8]) -> bool {
    data.windows(SECRET.len()).any(|part| part == SECRET)
}

fn join(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(payload.len() + 2).unwrap().to_be_bytes();
    join(&[&[0xFF, marker], &length, payload])
}

/// An Exif block with a place, a camera, an orientation and a preview.
fn exif(orientation: u16, big: bool) -> Vec<u8> {
    let short = |n: u16| if big { n.to_be_bytes() } else { n.to_le_bytes() };
    let long = |n: u32| if big { n.to_be_bytes() } else { n.to_le_bytes() };
    let mut block = join(&[if big { b"MM" } else { b"II" }, &short(42), &long(8), &short(3)]);
    for (tag, value) in [(0x010F, 0), (0x0112, orientation), (0x8825, 0)] {
        block.extend(join(&[&short(tag), &short(3), &long(1), &short(value), &short(0)]));
    }
    block.extend(long(50));
    block.extend(SECRET);
    block
}

const SCAN_DATA: &[u8] = &[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0xFF, 0xFF];

/// Everything a clean JPEG has to keep, in order.
fn picture() -> Vec<u8> {
    join(&[
        &segment(0xEE, b"Adobe\0\x64\0\0\0\0\x02"),
        &segment(0xE2, b"ICC_PROFILE\0\x01\x01profile"),
        &segment(0xDB, &[0; 65]),
        &segment(0xC2, &[8, 0, 1, 0, 1, 1, 1, 0x11, 0]),
        &segment(0xC4, &[0; 17]),
        // Two scans, as in a progressive picture.
        &segment(0xDA, &[1, 1, 0, 0, 0, 0]),
        SCAN_DATA,
        &segment(0xDA, &[1, 1, 0, 1, 63, 0]),
        &[0x78],
    ])
}

fn jpeg_with_everything(orientation: u16, big: bool) -> Vec<u8> {
    let exif = join(&[b"Exif\0\0", &exif(orientation, big)]);
    let xmp = join(&[b"http://ns.adobe.com/xap/1.0/\0<x exif:GPSLatitude=", SECRET]);
    let more_xmp = join(&[b"http://ns.adobe.com/xmp/extension/\0", SECRET]);
    join(&[
        &[0xFF, 0xD8],
        &segment(0xE0, &join(&[b"JFIF\0\x01\x02\0\0\x01\0\x01\x04\x01", SECRET])),
        &segment(0xE0, &join(&[b"JFXX\0", SECRET])),
        &segment(0xE1, &exif),
        &segment(0xE1, &xmp),
        &segment(0xE1, &more_xmp),
        &segment(0xE2, &join(&[b"MPF\0", SECRET])),
        &segment(0xEB, &join(&[b"JUMBF", SECRET])),
        &segment(0xED, &join(&[b"Photoshop 3.0\0", SECRET])),
        &segment(0xFE, SECRET),
        &picture(),
        &[0xFF, 0xD9],
        // A second picture and a video, as phones add them.
        &[0xFF, 0xD8],
        &segment(0xE1, &exif),
        &[0xFF, 0xD9],
        b"\0\0\0\x18ftypmp42",
        SECRET,
    ])
}

fn only_orientation(turn: u16) -> Vec<u8> {
    join(&[b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01", &turn.to_be_bytes(), &[0; 6]])
}

#[test]
fn jpeg_keeps_the_picture_and_the_way_up_and_nothing_else() {
    for big in [false, true] {
        for turn in 1..=8 {
            let cleaned = clean(&jpeg_with_everything(turn, big)).unwrap();
            assert!(!holds_secret(&cleaned.bytes));
            let header = segment(0xE0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
            let way_up = if turn == 1 {
                Vec::new()
            } else {
                segment(0xE1, &join(&[b"Exif\0\0", &only_orientation(turn)]))
            };
            let expected = join(&[&[0xFF, 0xD8], &header, &way_up, &picture(), &[0xFF, 0xD9]]);
            assert_eq!(cleaned.bytes, expected);
            assert_eq!(
                cleaned.removed,
                BTreeSet::from([
                    Detail::Location,
                    Detail::Camera,
                    Detail::Text,
                    Detail::Preview,
                    Detail::Attached,
                    Detail::Other,
                ])
            );
            let again = clean(&cleaned.bytes).unwrap();
            assert!(again.removed.is_empty());
            assert_eq!(again.bytes, cleaned.bytes);
        }
    }
}

fn png_chunk(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let named = join(&[name, content]);
    let length = u32::try_from(content.len()).unwrap().to_be_bytes();
    join(&[&length, &named, &crc32fast::hash(&named).to_be_bytes()])
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn png_with_everything() -> Vec<u8> {
    let animation = [
        png_chunk(b"acTL", &[0; 8]),
        png_chunk(b"fcTL", &[0; 26]),
        png_chunk(b"IDAT", b"pixels"),
        png_chunk(b"fdAT", b"more pixels"),
    ]
    .concat();
    join(&[
        PNG,
        &png_chunk(b"IHDR", &[0; 13]),
        &png_chunk(b"eXIf", &exif(6, true)),
        &png_chunk(b"tEXt", &join(&[b"Comment\0", SECRET])),
        &png_chunk(b"zTXt", SECRET),
        &png_chunk(b"iTXt", &join(&[b"XML:com.adobe.xmp\0GPS", SECRET])),
        &png_chunk(b"tIME", &[7, 0xEA, 1, 1, 0, 0, 0]),
        &png_chunk(b"prVt", SECRET),
        &animation,
        &png_chunk(b"IEND", b""),
        SECRET,
    ])
}

#[test]
fn png_keeps_the_picture() {
    let cleaned = clean(&png_with_everything()).unwrap();
    assert!(!holds_secret(&cleaned.bytes));
    let expected = join(&[
        PNG,
        &png_chunk(b"IHDR", &[0; 13]),
        &png_chunk(b"eXIf", &only_orientation(6)),
        &png_chunk(b"acTL", &[0; 8]),
        &png_chunk(b"fcTL", &[0; 26]),
        &png_chunk(b"IDAT", b"pixels"),
        &png_chunk(b"fdAT", b"more pixels"),
        &png_chunk(b"IEND", b""),
    ]);
    assert_eq!(cleaned.bytes, expected);
    assert!(cleaned.removed.contains(&Detail::Taken));
    assert!(clean(&cleaned.bytes).unwrap().removed.is_empty());
}

#[test]
fn png_with_an_unknown_needed_chunk_is_refused() {
    let data = join(&[PNG, &png_chunk(b"IHDR", &[0; 13]), &png_chunk(b"NEED", b"x")]);
    assert_eq!(clean(&data).unwrap_err(), PhotoError::Damaged);
}

fn riff_chunk(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let length = u32::try_from(content.len()).unwrap().to_le_bytes();
    let padding: &[u8] = if content.len() % 2 == 1 { b"\0" } else { b"" };
    join(&[name, &length, content, padding])
}

fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let inside = chunks.concat();
    let size = u32::try_from(inside.len() + 4).unwrap().to_le_bytes();
    join(&[b"RIFF", &size, b"WEBP", &inside])
}

fn webp_with_everything() -> Vec<u8> {
    let frame = join(&[&[0; 16], &riff_chunk(b"VP8L", b"odd"), &riff_chunk(b"zzzz", SECRET)]);
    let file = riff(&[
        riff_chunk(b"VP8X", &[0x2E, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        riff_chunk(b"ICCP", b"profile"),
        riff_chunk(b"ANIM", &[0; 6]),
        riff_chunk(b"ANMF", &frame),
        riff_chunk(b"EXIF", &exif(3, false)),
        riff_chunk(b"XMP ", SECRET),
        riff_chunk(b"more", SECRET),
    ]);
    join(&[&file, SECRET])
}

#[test]
fn webp_keeps_the_picture() {
    let cleaned = clean(&webp_with_everything()).unwrap();
    assert!(!holds_secret(&cleaned.bytes));
    let frame = join(&[&[0; 16], &riff_chunk(b"VP8L", b"odd")]);
    let expected = riff(&[
        // The colour profile and animation bits stay, the XMP bit goes.
        riff_chunk(b"VP8X", &[0x2A, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        riff_chunk(b"ICCP", b"profile"),
        riff_chunk(b"ANIM", &[0; 6]),
        riff_chunk(b"ANMF", &frame),
        riff_chunk(b"EXIF", &only_orientation(3)),
    ]);
    assert_eq!(cleaned.bytes, expected);
    assert!(clean(&cleaned.bytes).unwrap().removed.is_empty());
}

#[test]
fn other_formats_are_refused() {
    assert_eq!(clean(b"").unwrap_err(), PhotoError::NotAPicture);
    assert_eq!(clean(b"GIF89a...").unwrap_err(), PhotoError::Unsupported("GIF"));
    let heic = clean(b"\0\0\0\x18ftypheic").unwrap_err();
    assert_eq!(heic, PhotoError::Unsupported("HEIC or AVIF"));
}

/// Cut off or scrambled files are refused or cleaned, and never crash.
#[test]
fn broken_files_do_not_crash() {
    for sample in [jpeg_with_everything(6, false), png_with_everything(), webp_with_everything()] {
        for length in 0..sample.len() {
            if let Ok(cleaned) = clean(&sample[..length]) {
                assert!(!holds_secret(&cleaned.bytes));
            }
        }
        for at in 0..sample.len() {
            for value in [0x00, 0x01, 0x7F, 0xFF, sample[at] ^ 0x80] {
                let mut broken = sample.clone();
                broken[at] = value;
                let _ = clean(&broken);
            }
        }
    }
}

#[test]
fn copies_never_replace_anything() {
    let folder = tempfile::tempdir().unwrap();
    let original = folder.path().join("beach.jpg");
    let data = jpeg_with_everything(6, false);
    fs::write(&original, &data).unwrap();
    let taken = folder.path().join("beach (details removed).jpg");
    fs::write(&taken, b"mine").unwrap();
    let notes = folder.path().join("notes.jpg");
    fs::write(&notes, b"not a picture").unwrap();

    let preview = look(&[original.clone(), notes.clone(), folder.path().join("gone.jpg")]);
    assert_eq!((preview.items.len(), preview.refused.len()), (1, 2));
    let report = save_copies(&preview, None, &mut |_| true);
    assert_eq!(report.saved, [folder.path().join("beach (details removed) (2).jpg")]);
    assert_eq!(fs::read(&original).unwrap(), data);
    assert_eq!(fs::read(&taken).unwrap(), b"mine");
    assert!(!holds_secret(&fs::read(&report.saved[0]).unwrap()));

    let elsewhere = tempfile::tempdir().unwrap();
    let report = save_copies(&preview, Some(elsewhere.path()), &mut |_| true);
    assert_eq!(report.saved, [elsewhere.path().join("beach (details removed).jpg")]);

    let report = save_copies(&preview, None, &mut |_| false);
    assert!(report.stopped && report.saved.is_empty());

    // A file that changed since it was shown is left alone.
    fs::write(&original, jpeg_with_everything(1, true).repeat(2)).unwrap();
    let report = save_copies(&preview, None, &mut |_| true);
    assert_eq!((report.saved.len(), report.failed.len()), (0, 1));
}

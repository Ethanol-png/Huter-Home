//! Round trips and tampering for the file encryption, on every cipher.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::io::{Read, Write};

use hu_crypto::{
    Cipher, CryptoError, Key32,
    stream::{self, CHUNK, OpenReader, SALT, SealWriter, TAG},
};
use proptest::prelude::*;

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn sizes_around_the_piece_boundary_survive() {
    let key = Key32::random().unwrap();
    for cipher in Cipher::ALL {
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 3 * CHUNK + 17] {
            let plain = pattern(len);
            let sealed = stream::seal(cipher, &key, b"file", &plain).unwrap();
            assert_eq!(sealed.len() as u64, stream::sealed_len(len as u64));
            let back = stream::open(cipher, &key, b"file", &sealed).unwrap();
            assert!(*back == plain, "{cipher:?} at {len}");
        }
    }
}

#[test]
fn wrong_key_context_or_cipher_is_refused() {
    let key = Key32::random().unwrap();
    for cipher in Cipher::ALL {
        let sealed = stream::seal(cipher, &key, b"a", b"hello").unwrap();
        assert!(stream::open(cipher, &Key32::random().unwrap(), b"a", &sealed).is_err());
        assert!(stream::open(cipher, &key, b"b", &sealed).is_err());
        for other in Cipher::ALL.into_iter().filter(|c| *c != cipher) {
            assert!(stream::open(other, &key, b"a", &sealed).is_err());
        }
    }
}

#[test]
fn cutting_the_file_anywhere_is_noticed() {
    let key = Key32::random().unwrap();
    let piece = CHUNK + TAG;
    for cipher in Cipher::ALL {
        let sealed = stream::seal(cipher, &key, b"", &pattern(3 * CHUNK)).unwrap();
        for keep in [
            0,
            SALT - 1,
            SALT,
            SALT + 5,
            SALT + piece - 1,
            SALT + piece,
            SALT + piece + 1,
            SALT + 2 * piece,
            sealed.len() - 1,
        ] {
            assert!(
                stream::open(cipher, &key, b"", &sealed[..keep]).is_err(),
                "{cipher:?} cut at {keep}"
            );
        }
    }
}

#[test]
fn pieces_cannot_be_swapped_repeated_or_appended() {
    let key = Key32::random().unwrap();
    let piece = CHUNK + TAG;
    for cipher in Cipher::ALL {
        let sealed = stream::seal(cipher, &key, b"", &vec![0; 3 * CHUNK]).unwrap();
        let (salt, body) = sealed.split_at(SALT);
        let p: Vec<&[u8]> = body.chunks(piece).collect();
        for order in [vec![1, 0, 2], vec![0, 0, 2], vec![0, 2], vec![0, 1, 2, 2]] {
            let mut bad = salt.to_vec();
            order.iter().for_each(|i| bad.extend_from_slice(p[*i]));
            assert!(stream::open(cipher, &key, b"", &bad).is_err(), "{order:?}");
        }
    }
}

#[test]
fn nothing_is_handed_out_after_a_failure() {
    let key = Key32::random().unwrap();
    let mut sealed = stream::seal(Cipher::default(), &key, b"", &pattern(2 * CHUNK)).unwrap();
    let last = sealed.len() - 1;
    sealed[last] ^= 1;
    let mut reader = OpenReader::new(sealed.as_slice(), Cipher::default(), &key, b"").unwrap();
    let mut first = vec![0; CHUNK];
    reader.read_exact(&mut first).unwrap();
    assert_eq!(first, pattern(CHUNK));
    for _ in 0..3 {
        let err = reader.read(&mut first).unwrap_err();
        assert_eq!(stream::from_io(err), CryptoError::Rejected);
    }
}

#[test]
fn a_writer_dropped_half_way_leaves_an_unreadable_file() {
    let key = Key32::random().unwrap();
    let mut out = Vec::new();
    let mut writer = SealWriter::new(&mut out, Cipher::default(), &key, b"").unwrap();
    writer.write_all(&pattern(2 * CHUNK + 5)).unwrap();
    drop(writer);
    assert!(stream::open(Cipher::default(), &key, b"", &out).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_content_in_any_write_sizes_survives(
        plain in prop::collection::vec(any::<u8>(), 0..200_000),
        step in 1usize..90_000,
        which in 0usize..3,
    ) {
        let key = Key32::random().unwrap();
        let cipher = Cipher::ALL[which];
        let mut writer = SealWriter::new(Vec::new(), cipher, &key, b"p").unwrap();
        for part in plain.chunks(step) {
            writer.write_all(part).unwrap();
        }
        let sealed = writer.finish().unwrap();
        prop_assert_eq!(sealed.len() as u64, stream::sealed_len(plain.len() as u64));
        prop_assert!(*stream::open(cipher, &key, b"p", &sealed).unwrap() == plain);
    }

    #[test]
    fn any_flipped_bit_is_noticed(
        len in 0usize..70_000,
        at in any::<prop::sample::Index>(),
        bit in 0u8..8,
        which in 0usize..3,
    ) {
        let key = Key32::random().unwrap();
        let cipher = Cipher::ALL[which];
        let mut sealed = stream::seal(cipher, &key, b"", &pattern(len)).unwrap();
        let i = at.index(sealed.len());
        sealed[i] ^= 1 << bit;
        prop_assert!(stream::open(cipher, &key, b"", &sealed).is_err());
    }
}

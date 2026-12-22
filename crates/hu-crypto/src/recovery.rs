//! The recovery code: a printed way back in when everything else is lost.

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{CryptoError, Key32, Result, keys::{derive_from, fill_random}};

/// Letters and digits that are hard to mix up (Crockford's base 32).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SECRET: usize = 24;
const CHARS: usize = 40;

/// 192 random bits, shown as eight groups of five characters. The last byte
/// is a checksum, so a typing mistake is noticed straight away.
#[derive(Clone)]
pub struct RecoveryCode(Zeroizing<[u8; SECRET]>);

impl RecoveryCode {
    /// A new random code.
    pub fn generate() -> Result<Self> {
        let mut bytes = Zeroizing::new([0; SECRET]);
        fill_random(bytes.as_mut_slice())?;
        Ok(Self(bytes))
    }

    /// Reads a code as typed. Ignores case, spaces and dashes, and accepts
    /// the letters O, I and L for the digits they look like.
    pub fn parse(text: &str) -> Result<Self> {
        let mut bits = Zeroizing::new(Vec::with_capacity(CHARS));
        for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
            let c = match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            };
            let value = ALPHABET
                .iter()
                .position(|a| char::from(*a) == c)
                .ok_or(CryptoError::Malformed("a recovery code only has letters and digits"))?;
            bits.push(value as u8);
        }
        if bits.len() != CHARS {
            return Err(CryptoError::Malformed("a recovery code has 40 letters and digits"));
        }
        let mut raw = Zeroizing::new([0u8; SECRET + 1]);
        for (chunk, out) in bits.chunks_exact(8).zip(raw.chunks_exact_mut(5)) {
            let word = chunk.iter().fold(0u64, |acc, v| (acc << 5) | u64::from(*v));
            out.copy_from_slice(&word.to_be_bytes()[3..]);
        }
        let mut secret = Zeroizing::new([0; SECRET]);
        secret.copy_from_slice(&raw[..SECRET]);
        if raw[SECRET] != checksum(&secret) {
            return Err(CryptoError::Malformed(
                "that recovery code has a typing mistake in it",
            ));
        }
        Ok(Self(secret))
    }

    /// The code as printed on the recovery card, for example
    /// `7K2QX-...-9M4TR`.
    pub fn to_text(&self) -> Zeroizing<String> {
        let mut raw = Zeroizing::new([0u8; SECRET + 1]);
        raw[..SECRET].copy_from_slice(self.0.as_slice());
        raw[SECRET] = checksum(&self.0);
        let mut out = Zeroizing::new(String::with_capacity(CHARS + 7));
        let mut written = 0;
        for chunk in raw.chunks_exact(5) {
            let mut word = [0u8; 8];
            word[3..].copy_from_slice(chunk);
            let word = u64::from_be_bytes(word);
            for i in (0..8).rev() {
                if written > 0 && written % 5 == 0 {
                    out.push('-');
                }
                out.push(char::from(ALPHABET[(word >> (i * 5)) as usize & 31]));
                written += 1;
            }
        }
        out
    }

    /// The key this code stands for. It already has 192 random bits, so it
    /// needs no slow password hashing.
    pub fn factor(&self) -> Key32 {
        derive_from(self.0.as_slice(), &[], &[b"hu-crypto/recovery-code/v1"])
    }
}

impl std::fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecoveryCode(hidden)")
    }
}

fn checksum(secret: &[u8; SECRET]) -> u8 {
    Sha256::new()
        .chain_update(b"hu-crypto/recovery-checksum/v1")
        .chain_update(secret)
        .finalize()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_and_reads_back() {
        for _ in 0..200 {
            let code = RecoveryCode::generate().unwrap();
            let text = code.to_text();
            assert_eq!(text.len(), 47);
            assert_eq!(text.split('-').count(), 8);
            let back = RecoveryCode::parse(&text).unwrap();
            assert_eq!(back.factor().expose(), code.factor().expose());
        }
    }

    #[test]
    fn forgives_case_spaces_and_lookalikes() {
        let code = RecoveryCode(Zeroizing::new([0; SECRET]));
        let sloppy = code
            .to_text()
            .replace('-', " ")
            .replace('0', "o")
            .replace('1', "l")
            .to_lowercase();
        let back = RecoveryCode::parse(&sloppy).unwrap();
        assert_eq!(back.factor().expose(), code.factor().expose());
    }

    #[test]
    fn typing_mistakes_are_named() {
        let code = RecoveryCode::generate().unwrap();
        let text = code.to_text();
        assert!(RecoveryCode::parse(&text[1..]).is_err());
        assert!(RecoveryCode::parse("not a code!").is_err());
        let mut noticed = 0;
        for i in 0..text.len() {
            let mut typo = text.as_bytes().to_vec();
            if typo[i] == b'-' {
                continue;
            }
            typo[i] = if typo[i] == b'7' { b'8' } else { b'7' };
            noticed += u32::from(RecoveryCode::parse(std::str::from_utf8(&typo).unwrap()).is_err());
        }
        // One checksum byte misses about 1 in 256.
        assert!(noticed >= 37, "only {noticed} of 40 noticed");
    }
}

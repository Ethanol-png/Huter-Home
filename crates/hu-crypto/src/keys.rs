//! Key material that wipes itself, and the one key-derivation helper.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{CryptoError, Result};

/// 32 secret bytes. Kept on the heap so that moving the value doesn't leave
/// copies on the stack, and wiped when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Key32(Box<[u8; 32]>);

impl Key32 {
    /// A fresh random key from the operating system.
    pub fn random() -> Result<Self> {
        let mut key = Self(Box::new([0; 32]));
        fill_random(key.0.as_mut_slice())?;
        Ok(key)
    }

    /// Takes a copy of `bytes`, which must be exactly 32 bytes long.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != 32 {
            return Err(CryptoError::Malformed("a key must be 32 bytes long"));
        }
        let mut key = Self(Box::new([0; 32]));
        key.0.copy_from_slice(bytes);
        Ok(key)
    }

    /// The raw bytes. Named so that every use stands out in review.
    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }

    /// Derives a separate key for one purpose with HKDF-SHA-256.
    pub fn derive(&self, salt: &[u8], info: &[&[u8]]) -> Self {
        derive_from(self.0.as_slice(), salt, info)
    }

    /// Both keys, one after the other, as input for a single derivation. The
    /// result is only predictable to someone who has both.
    pub fn join(&self, other: &Self) -> JoinedKey {
        let mut both = JoinedKey(Box::new([0; 64]));
        both.0[..32].copy_from_slice(self.0.as_slice());
        both.0[32..].copy_from_slice(other.0.as_slice());
        both
    }

    /// HMAC-SHA-256 over `parts`, each prefixed with its length so that
    /// different splits of the same bytes give different results.
    pub fn mac(&self, parts: &[&[u8]]) -> [u8; 32] {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(self.0.as_slice())
            .expect("HMAC accepts any key length");
        for part in parts {
            mac.update(&(part.len() as u64).to_be_bytes());
            mac.update(part);
        }
        mac.finalize().into_bytes().into()
    }

    /// Checks a tag made by [`Key32::mac`] in constant time.
    pub fn verify_mac(&self, parts: &[&[u8]], tag: &[u8]) -> Result<()> {
        if bool::from(self.mac(parts).as_slice().ct_eq(tag)) {
            Ok(())
        } else {
            Err(CryptoError::Rejected)
        }
    }
}

/// Two keys that are only useful together. See [`Key32::join`].
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct JoinedKey(Box<[u8; 64]>);

impl JoinedKey {
    /// Derives a key that depends on both halves with HKDF-SHA-256.
    pub fn derive(&self, salt: &[u8], info: &[&[u8]]) -> Key32 {
        derive_from(self.0.as_slice(), salt, info)
    }
}

impl std::fmt::Debug for Key32 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key32(hidden)")
    }
}

/// HKDF-SHA-256 with a length-prefixed `info`, so that no two lists of parts
/// can produce the same key by accident.
pub(crate) fn derive_from(ikm: &[u8], salt: &[u8], info: &[&[u8]]) -> Key32 {
    let mut out = Key32(Box::new([0; 32]));
    expand(ikm, salt, info, out.0.as_mut_slice());
    out
}

pub(crate) fn expand(ikm: &[u8], salt: &[u8], info: &[&[u8]], out: &mut [u8]) {
    let mut joined = Vec::new();
    for part in info {
        joined.extend_from_slice(&(part.len() as u32).to_be_bytes());
        joined.extend_from_slice(part);
    }
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(&joined, out)
        .expect("output is far below HKDF's limit");
}

/// Fills `buf` with random bytes from the operating system.
pub fn fill_random(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|_| CryptoError::NoRandomness)
}

/// A random array, for salts and identifiers.
pub fn random_array<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0; N];
    fill_random(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_the_key() {
        let key = Key32::from_slice(&[7; 32]).unwrap();
        assert_eq!(format!("{key:?}"), "Key32(hidden)");
    }

    #[test]
    fn info_parts_do_not_run_together() {
        let key = Key32::from_slice(&[1; 32]).unwrap();
        let a = key.derive(b"salt", &[b"ab", b"c"]);
        let b = key.derive(b"salt", &[b"a", b"bc"]);
        assert_ne!(a.expose(), b.expose());
        assert_ne!(key.mac(&[b"ab", b"c"]), key.mac(&[b"a", b"bc"]));
    }

    #[test]
    fn mac_rejects_changes_and_short_tags() {
        let key = Key32::random().unwrap();
        let tag = key.mac(&[b"header"]);
        key.verify_mac(&[b"header"], &tag).unwrap();
        assert!(key.verify_mac(&[b"Header"], &tag).is_err());
        assert!(key.verify_mac(&[b"header"], &tag[..31]).is_err());
        assert!(key.verify_mac(&[b"header"], &[]).is_err());
    }
}

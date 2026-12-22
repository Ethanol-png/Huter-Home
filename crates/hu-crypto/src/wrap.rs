//! Encrypting one key with another ("wrapping").

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use zeroize::Zeroizing;

use crate::{CryptoError, Key32, Result, keys::random_array};

/// Length of a wrapped key: 24-byte nonce, 32-byte key, 16-byte tag.
pub const WRAPPED_LEN: usize = 24 + 32 + 16;

/// Encrypts `key` under `wrapping_key` with XChaCha20-Poly1305 and a random
/// nonce. `context` must be given again, unchanged, to unwrap.
pub fn wrap_key(wrapping_key: &Key32, key: &Key32, context: &[u8]) -> Result<Vec<u8>> {
    let nonce: [u8; 24] = random_array()?;
    let sealed = XChaCha20Poly1305::new(wrapping_key.expose().into())
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: key.expose(),
                aad: context,
            },
        )
        .map_err(|_| CryptoError::Rejected)?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Reverses [`wrap_key`].
pub fn unwrap_key(wrapping_key: &Key32, wrapped: &[u8], context: &[u8]) -> Result<Key32> {
    if wrapped.len() != WRAPPED_LEN {
        return Err(CryptoError::Rejected);
    }
    let (nonce, sealed) = wrapped.split_at(24);
    let nonce: [u8; 24] = nonce.try_into().map_err(|_| CryptoError::Rejected)?;
    let plain = XChaCha20Poly1305::new(wrapping_key.expose().into())
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: sealed,
                aad: context,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Rejected)?;
    Key32::from_slice(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_every_kind_of_tampering() {
        let kek = Key32::random().unwrap();
        let key = Key32::random().unwrap();
        let wrapped = wrap_key(&kek, &key, b"slot 1").unwrap();
        assert_eq!(wrapped.len(), WRAPPED_LEN);
        assert_eq!(
            unwrap_key(&kek, &wrapped, b"slot 1").unwrap().expose(),
            key.expose()
        );
        assert!(unwrap_key(&kek, &wrapped, b"slot 2").is_err());
        assert!(unwrap_key(&Key32::random().unwrap(), &wrapped, b"slot 1").is_err());
        assert!(unwrap_key(&kek, &wrapped[1..], b"slot 1").is_err());
        for i in 0..wrapped.len() {
            let mut bad = wrapped.clone();
            bad[i] ^= 1;
            assert!(unwrap_key(&kek, &bad, b"slot 1").is_err(), "byte {i}");
        }
    }
}

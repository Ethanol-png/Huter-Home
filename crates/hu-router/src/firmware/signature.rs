//! Checks OpenWrt's release signature.
//!
//! OpenWrt signs the `sha256sums` file of every release folder with its build
//! key. The public half is built into Hüter, so a tampered download server or
//! mirror can't swap an image.

use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};
use pgp::crypto::hash::HashAlgorithm;
use pgp::packet::{Signature, SignatureType};
use pgp::types::{KeyDetails, Tag};
use time::{Duration, OffsetDateTime};

/// "OpenWrt Build System (Nitrokey3)", used for all releases since 23.05.
/// Announced by OpenWrt in its keyring repository, commits 6b42a5c8 (2023) and
/// f0670054 (2025, naming it for 25.12).
const OPENWRT_KEY: &str = include_str!("openwrt-build-key.asc");
pub const OPENWRT_FINGERPRINT: &str = "8a8bc12f46b836c0f9cdb36f1d53d1877742e911";

/// Clocks of home PCs are sometimes a little off.
const CLOCK_SLACK: Duration = Duration::days(1);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SignatureError {
    #[error("the public key can't be read")]
    BadKey,
    #[error("the signature file can't be read")]
    Unreadable,
    #[error("the signature is not from a key Hüter trusts for this")]
    NotTrusted,
    #[error("the signature uses an outdated method")]
    WeakMethod,
    #[error("the signature is dated in the future")]
    FromTheFuture,
}

/// A public key that may sign firmware.
#[derive(Debug, Clone)]
pub struct TrustedKey {
    key: SignedPublicKey,
}

impl TrustedKey {
    /// The key OpenWrt signs its releases with.
    pub fn openwrt() -> Result<Self, SignatureError> {
        let trusted = Self::from_armored(OPENWRT_KEY)?;
        if trusted.fingerprint() != OPENWRT_FINGERPRINT {
            return Err(SignatureError::BadKey);
        }
        Ok(trusted)
    }

    /// Another key, for people who build their own firmware and for tests. The
    /// app and the command line only ever use [`TrustedKey::openwrt`].
    pub fn from_armored(text: &str) -> Result<Self, SignatureError> {
        let (key, _) = SignedPublicKey::from_string(text).map_err(|_| SignatureError::BadKey)?;
        for subkey in &key.public_subkeys {
            subkey.verify_bindings(&key.primary_key).map_err(|_| SignatureError::BadKey)?;
        }
        let trusted = Self { key };
        if trusted.own_statements().next().is_none() {
            return Err(SignatureError::BadKey);
        }
        Ok(trusted)
    }

    /// What the key says about itself. Other people's signatures on it are
    /// left out: OpenWrt's older keys vouch for the current one, but Hüter
    /// knows it by its fingerprint.
    fn own_statements(&self) -> impl Iterator<Item = &Signature> {
        let primary = &self.key.primary_key;
        self.key.details.users.iter().flat_map(move |user| {
            user.signatures
                .iter()
                .filter(move |s| s.verify_certification(primary, Tag::UserId, &user.id).is_ok())
        })
    }

    pub fn fingerprint(&self) -> String {
        self.key.primary_key.fingerprint().to_string().to_lowercase()
    }

    /// Checks `signature` over `data`. Returns when it was made.
    pub fn verify(
        &self,
        data: &[u8],
        signature: &str,
        now: OffsetDateTime,
    ) -> Result<OffsetDateTime, SignatureError> {
        let (detached, _) =
            DetachedSignature::from_string(signature).map_err(|_| SignatureError::Unreadable)?;
        let sig = &detached.signature;

        if sig.typ() != Some(SignatureType::Binary) {
            return Err(SignatureError::WeakMethod);
        }
        if !matches!(
            sig.hash_alg(),
            Some(HashAlgorithm::Sha256 | HashAlgorithm::Sha384 | HashAlgorithm::Sha512)
        ) {
            return Err(SignatureError::WeakMethod);
        }
        let made = created(sig).ok_or(SignatureError::Unreadable)?;
        if made > now + CLOCK_SLACK {
            return Err(SignatureError::FromTheFuture);
        }

        if self.primary_may_sign(made) && detached.verify(&self.key.primary_key, data).is_ok() {
            return Ok(made);
        }
        for subkey in &self.key.public_subkeys {
            let bound = subkey.signatures.iter().any(|b| {
                b.typ() == Some(SignatureType::SubkeyBinding)
                    && allows_signing(b, subkey.key.created_at().into(), made)
            });
            let revoked =
                subkey.signatures.iter().any(|b| b.typ() == Some(SignatureType::SubkeyRevocation));
            if bound && !revoked && detached.verify(&subkey.key, data).is_ok() {
                return Ok(made);
            }
        }
        Err(SignatureError::NotTrusted)
    }

    fn primary_may_sign(&self, made: OffsetDateTime) -> bool {
        let born = self.key.primary_key.created_at().into();
        self.key.details.revocation_signatures.is_empty()
            && self.own_statements().any(|s| allows_signing(s, born, made))
    }
}

fn created(sig: &Signature) -> Option<OffsetDateTime> {
    sig.created().map(|t| std::time::SystemTime::from(t).into())
}

fn allows_signing(binding: &Signature, born: std::time::SystemTime, made: OffsetDateTime) -> bool {
    let born = OffsetDateTime::from(born);
    let alive = made >= born
        && binding
            .key_expiration_time()
            .and_then(|life| life.as_secs())
            .is_none_or(|life| made < born + Duration::seconds(life.into()));
    alive && binding.key_flags().sign()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    // The real files from downloads.openwrt.org/releases/25.12.7/targets/x86/64.
    const SUMS: &[u8] = include_bytes!("../../tests/data/openwrt-25.12.7-x86-64.sha256sums.gz");
    const SIGNATURE: &str = include_str!("../../tests/data/openwrt-25.12.7-x86-64.sha256sums.asc");

    fn sums() -> Vec<u8> {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(SUMS).read_to_end(&mut out).unwrap();
        out
    }

    fn after_release() -> OffsetDateTime {
        time::macros::datetime!(2026-12-22 00:00 UTC)
    }

    #[test]
    fn accepts_a_real_openwrt_release() {
        let made = TrustedKey::openwrt().unwrap().verify(&sums(), SIGNATURE, after_release());
        assert_eq!(made.unwrap().date(), time::macros::date!(2026 - 12 - 19));
    }

    #[test]
    fn refuses_a_list_with_one_changed_character() {
        let mut data = sums();
        data[100] ^= 1;
        assert_eq!(
            TrustedKey::openwrt().unwrap().verify(&data, SIGNATURE, after_release()),
            Err(SignatureError::NotTrusted)
        );
    }

    #[test]
    fn refuses_a_signature_from_the_future() {
        assert_eq!(
            TrustedKey::openwrt().unwrap().verify(
                &sums(),
                SIGNATURE,
                time::macros::datetime!(2026-12-01 00:00 UTC)
            ),
            Err(SignatureError::FromTheFuture)
        );
    }

    #[test]
    fn refuses_junk() {
        let key = TrustedKey::openwrt().unwrap();
        for junk in ["", "hello", "-----BEGIN PGP SIGNATURE-----\n\n-----END PGP SIGNATURE-----"] {
            assert_eq!(key.verify(&sums(), junk, after_release()), Err(SignatureError::Unreadable));
        }
    }
}

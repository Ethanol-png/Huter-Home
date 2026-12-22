//! Turning a password into a key with Argon2id (RFC 9106).

use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::{CryptoError, Key32, Result};

/// How much work one password guess costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KdfParams {
    /// Memory in KiB.
    pub memory_kib: u32,
    /// Number of passes over that memory.
    pub passes: u32,
    /// Lanes that can run in parallel.
    pub lanes: u32,
}

impl KdfParams {
    /// 256 MiB, 3 passes, 4 lanes: well under a second to unlock on a normal
    /// PC, and 256 MiB of memory for every guess an attacker makes.
    pub const RECOMMENDED: Self = Self {
        memory_kib: 256 * 1024,
        passes: 3,
        lanes: 4,
    };

    /// The least this crate accepts (OWASP's minimum for Argon2id). Only
    /// tests and very old PCs should come near it.
    pub const MINIMUM: Self = Self {
        memory_kib: 19 * 1024,
        passes: 2,
        lanes: 1,
    };

    /// Refuses settings that are too weak, or so large that opening a hostile
    /// file would freeze the PC.
    pub fn validate(&self) -> Result<()> {
        const MAX_MEMORY_KIB: u32 = 1024 * 1024;
        const MAX_WORK_KIB: u64 = 8 * 1024 * 1024;

        if self.memory_kib < Self::MINIMUM.memory_kib || self.passes < Self::MINIMUM.passes {
            return Err(CryptoError::Unsupported("password hashing is too weak"));
        }
        let work = u64::from(self.memory_kib) * u64::from(self.passes);
        if self.memory_kib > MAX_MEMORY_KIB || work > MAX_WORK_KIB {
            return Err(CryptoError::Unsupported("password hashing is too heavy"));
        }
        if !(1..=16).contains(&self.lanes) {
            return Err(CryptoError::Unsupported("password hashing lanes"));
        }
        Ok(())
    }
}

/// Derives a key from a password. The password is normalised to Unicode NFKC
/// first, so "ü" typed on a Mac, on Windows and on Linux is the same password.
pub fn derive_from_password(password: &str, salt: &[u8; 16], params: KdfParams) -> Result<Key32> {
    params.validate()?;
    let normalised = Zeroizing::new(password.nfkc().collect::<String>());
    hash(normalised.as_bytes(), salt, params)
}

fn hash(password: &[u8], salt: &[u8], params: KdfParams) -> Result<Key32> {
    let argon_params = Params::new(params.memory_kib, params.passes, params.lanes, Some(32))
        .map_err(|_| CryptoError::Unsupported("password hashing settings"))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params)
        .hash_password_into(password, salt, out.as_mut_slice())
        .map_err(|_| CryptoError::Unsupported("password hashing settings"))?;
    Key32::from_slice(out.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made with the reference `argon2` command line tool:
    /// `echo -n password | argon2 somesalt -id -t 2 -m 16 -p 1 -l 32`
    /// (from the reference implementation's own test file).
    #[test]
    fn matches_the_reference_implementation() {
        let params = KdfParams {
            memory_kib: 65536,
            passes: 2,
            lanes: 1,
        };
        let key = hash(b"password", b"somesalt", params).unwrap();
        assert_eq!(
            hex::encode(key.expose()),
            "09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7"
        );
    }

    #[test]
    fn same_letters_typed_differently_are_the_same_password() {
        let salt = [3; 16];
        let composed = derive_from_password("H\u{fc}ter", &salt, KdfParams::MINIMUM).unwrap();
        let decomposed = derive_from_password("Hu\u{308}ter", &salt, KdfParams::MINIMUM).unwrap();
        assert_eq!(composed.expose(), decomposed.expose());
    }

    #[test]
    fn refuses_settings_outside_the_safe_range() {
        let ok = KdfParams::RECOMMENDED;
        ok.validate().unwrap();
        for bad in [
            KdfParams { memory_kib: 1024, ..ok },
            KdfParams { memory_kib: u32::MAX, ..ok },
            KdfParams { passes: 1, ..ok },
            KdfParams { passes: u32::MAX, ..ok },
            KdfParams { lanes: 0, ..ok },
            KdfParams { lanes: 200, ..ok },
        ] {
            assert!(bad.validate().is_err(), "{bad:?} should be refused");
        }
    }
}

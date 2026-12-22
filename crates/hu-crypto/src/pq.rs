//! Post-quantum keys: opening a drive with a key file instead of a password.
//!
//! These are standard `age` keys (`age1pq1...`), a hybrid of ML-KEM-768
//! (NIST FIPS 203) and X25519. An attacker has to break **both** to get in, so
//! a flaw in the newer half alone doesn't open the drive. Because the format
//! is `age`'s, not ours, the `age` command line tool (1.3 or newer) can open a
//! wrapped drive key without Huter.
//!
//! # What this can and can't promise
//!
//! A drive opened by a password alone already uses only 256-bit symmetric
//! encryption, which quantum computers are not expected to break. The
//! post-quantum type matters when a drive is opened by a *key pair*: for
//! example a drive made for somebody else's public key. With an older key
//! pair type, someone could copy the drive now and open it years later with a
//! quantum computer.

use std::{
    io::{Read, Write},
    str::FromStr,
};

use age::{
    armor::{ArmoredReader, ArmoredWriter, Format},
    secrecy::{ExposeSecret, SecretString},
};
use zeroize::Zeroizing;

use crate::{CryptoError, Key32, Result};

/// Key files are a few kilobytes at most.
const MAX_KEY_FILE: usize = 64 * 1024;
/// scrypt work for a key file's passphrase: 2^18, which is `age`'s own default
/// and needs 256 MiB for every guess.
const WORK_FACTOR: u8 = 18;
/// Most work accepted when opening one: 2^20, which needs 1 GiB. Without a
/// limit, a hostile key file could freeze the PC.
const MAX_WORK_FACTOR: u8 = 20;

/// The public half. Safe to share: it can lock a drive but never open one.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey(age::pq::Recipient);

impl PublicKey {
    /// Reads an `age1pq1...` public key.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        if text.starts_with("age1") && !text.starts_with("age1pq1") {
            return Err(CryptoError::Malformed(
                "that is an older age key, which isn't post-quantum; it should start with age1pq1",
            ));
        }
        age::pq::Recipient::from_str(text)
            .map(Self)
            .map_err(|_| CryptoError::Malformed("that isn't a post-quantum public key"))
    }

    /// Locks a drive key so that only the matching [`KeyPair`] can get it back.
    pub fn wrap(&self, key: &Key32) -> Result<Vec<u8>> {
        age::encrypt(&self.0, key.expose()).map_err(|_| CryptoError::Rejected)
    }
}

impl std::fmt::Display for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PublicKey({:.20}...)", self.0.to_string())
    }
}

/// Both halves. Lives in a key file that must be kept away from the drive.
#[derive(Clone)]
pub struct KeyPair(age::pq::Identity);

impl KeyPair {
    /// A new random key pair.
    pub fn generate() -> Self {
        Self(age::pq::Identity::generate())
    }

    /// The half to share.
    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.0.to_public())
    }

    /// Gets a drive key back.
    pub fn unwrap(&self, wrapped: &[u8]) -> Result<Key32> {
        let plain = age::decrypt(&self.0, wrapped)
            .map(Zeroizing::new)
            .map_err(|_| CryptoError::Rejected)?;
        Key32::from_slice(&plain)
    }

    /// Makes the key file: a passphrase-protected `age` identity file.
    pub fn to_key_file(&self, passphrase: &str) -> Result<Vec<u8>> {
        self.write_key_file(passphrase, WORK_FACTOR)
    }

    fn write_key_file(&self, passphrase: &str, work_factor: u8) -> Result<Vec<u8>> {
        if passphrase.is_empty() {
            return Err(CryptoError::Malformed("a key file needs a passphrase"));
        }
        let secret = self.0.to_string();
        let text = Zeroizing::new(format!(
            "# Huter Drive post-quantum key. Keep it away from the drive it opens.\n\
             # public key: {}\n{}\n",
            self.public_key(),
            secret.expose_secret(),
        ));
        let mut recipient = age::scrypt::Recipient::new(SecretString::from(passphrase.to_owned()));
        recipient.set_work_factor(work_factor);
        let encryptor =
            age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
                .map_err(|_| CryptoError::Rejected)?;
        let run = || -> std::io::Result<Vec<u8>> {
            let armor = ArmoredWriter::wrap_output(Vec::new(), Format::AsciiArmor)?;
            let mut w = encryptor.wrap_output(armor)?;
            w.write_all(text.as_bytes())?;
            w.finish()?.finish()
        };
        run().map_err(|_| CryptoError::Rejected)
    }

    /// Opens a key file. Also reads one made by `age-keygen -pq`, protected
    /// with `age -p` or not.
    pub fn from_key_file(file: &[u8], passphrase: &str) -> Result<Self> {
        if file.len() > MAX_KEY_FILE {
            return Err(CryptoError::Malformed("that isn't a key file"));
        }
        if let Some(pair) = find_identity(file)? {
            return Ok(pair);
        }
        let decryptor = age::Decryptor::new(ArmoredReader::new(file))
            .map_err(|_| CryptoError::Malformed("that isn't a key file"))?;
        if !decryptor.is_scrypt() {
            return Err(CryptoError::Malformed("that isn't a key file"));
        }
        let mut identity = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
        identity.set_max_work_factor(MAX_WORK_FACTOR);
        let mut plain = Zeroizing::new(Vec::with_capacity(MAX_KEY_FILE));
        decryptor
            .decrypt(std::iter::once(&identity as &dyn age::Identity))
            .map_err(|err| match err {
                age::DecryptError::ExcessiveWork { .. } => {
                    CryptoError::Unsupported("this key file needs too much work to open")
                }
                _ => CryptoError::Rejected,
            })?
            .take(MAX_KEY_FILE as u64)
            .read_to_end(&mut plain)
            .map_err(|_| CryptoError::Rejected)?;
        find_identity(&plain)?.ok_or(CryptoError::Malformed(
            "that key file has no post-quantum key in it",
        ))
    }
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyPair(hidden)")
    }
}

/// Finds the first post-quantum identity line in a plain identity file.
fn find_identity(text: &[u8]) -> Result<Option<KeyPair>> {
    let Ok(text) = std::str::from_utf8(text) else {
        return Ok(None);
    };
    text.lines()
        .map(str::trim)
        .find(|line| line.starts_with("AGE-SECRET-KEY-PQ-1"))
        .map(|line| {
            age::pq::Identity::from_str(line)
                .map(KeyPair)
                .map_err(|_| CryptoError::Malformed("the key in that file is damaged"))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_matching_key_opens() {
        let owner = KeyPair::generate();
        let other = KeyPair::generate();
        let key = Key32::random().unwrap();
        let wrapped = owner.public_key().wrap(&key).unwrap();
        assert_eq!(owner.unwrap(&wrapped).unwrap().expose(), key.expose());
        assert!(other.unwrap(&wrapped).is_err());
    }

    #[test]
    fn the_wrapped_key_really_uses_the_hybrid_recipient() {
        let wrapped = KeyPair::generate()
            .public_key()
            .wrap(&Key32::random().unwrap())
            .unwrap();
        let header = String::from_utf8_lossy(&wrapped);
        assert!(header.contains("-> mlkem768x25519 "), "{header:.80}");
        assert!(!header.contains("-> X25519 "));
    }

    #[test]
    fn key_file_needs_its_passphrase() {
        let pair = KeyPair::generate();
        let file = pair.write_key_file("otter lamp", 10).unwrap();
        assert!(file.starts_with(b"-----BEGIN AGE ENCRYPTED FILE-----"));
        let back = KeyPair::from_key_file(&file, "otter lamp").unwrap();
        assert_eq!(back.public_key(), pair.public_key());
        assert_eq!(
            KeyPair::from_key_file(&file, "otter lamb").unwrap_err(),
            CryptoError::Rejected
        );
        assert!(pair.to_key_file("").is_err());
    }

    #[test]
    fn public_keys_read_back_and_older_ones_are_explained() {
        let key = KeyPair::generate().public_key();
        assert_eq!(PublicKey::parse(&format!(" {key}\n")).unwrap(), key);
        let old = "age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p";
        let err = PublicKey::parse(old).unwrap_err().to_string();
        assert!(err.contains("isn't post-quantum"), "{err}");
        assert!(PublicKey::parse("hello").is_err());
    }

    #[test]
    fn junk_is_not_a_key_file() {
        for junk in [&b""[..], b"hello", &[0xff; 200], &vec![b'a'; MAX_KEY_FILE + 1]] {
            assert!(KeyPair::from_key_file(junk, "x").is_err());
        }
    }
}

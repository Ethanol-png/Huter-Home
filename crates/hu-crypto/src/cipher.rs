//! The ciphers a person can pick from.

use serde::{Deserialize, Serialize};

/// How file contents are encrypted. All three are authenticated ciphers with
/// 256-bit keys: a changed or damaged file is refused, never shown wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Cipher {
    /// XChaCha20-Poly1305. Fast on every PC, including ones without AES
    /// hardware. The default.
    #[default]
    #[serde(rename = "xchacha20-poly1305")]
    XChaCha20Poly1305,
    /// AES-256-GCM (NIST SP 800-38D). Fastest where the processor has AES
    /// instructions, which most PCs do.
    #[serde(rename = "aes-256-gcm")]
    Aes256Gcm,
    /// AES-256-GCM-SIV (RFC 8452). Like AES-256-GCM, but stays safe even if a
    /// nonce were ever repeated.
    #[serde(rename = "aes-256-gcm-siv")]
    Aes256GcmSiv,
}

impl Cipher {
    /// Every cipher, in the order the menu shows them.
    pub const ALL: [Cipher; 3] = [
        Cipher::XChaCha20Poly1305,
        Cipher::Aes256Gcm,
        Cipher::Aes256GcmSiv,
    ];

    /// The name used in files and settings. Never changes once released.
    pub const fn id(self) -> &'static str {
        match self {
            Cipher::XChaCha20Poly1305 => "xchacha20-poly1305",
            Cipher::Aes256Gcm => "aes-256-gcm",
            Cipher::Aes256GcmSiv => "aes-256-gcm-siv",
        }
    }

    /// Looks a cipher up by [`Cipher::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }
}

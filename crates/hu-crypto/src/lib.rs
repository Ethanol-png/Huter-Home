//! All cryptography in Huter Home goes through this crate.
//!
//! Nothing here is a home-made cipher. Every primitive comes from a published
//! library (see `README.md` for the list and for which of them have been
//! independently audited). This crate only decides *how* they are combined,
//! and that combination is written down in `docs/formats/drive-v1.md`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod authenticator;
pub mod cipher;
mod error;
pub mod kdf;
pub mod keys;
pub mod login;
pub mod password;
pub mod pq;
pub mod recovery;
pub mod stream;
pub mod wireguard;
pub mod wrap;

pub use cipher::Cipher;
pub use error::{CryptoError, Result};
pub use keys::Key32;

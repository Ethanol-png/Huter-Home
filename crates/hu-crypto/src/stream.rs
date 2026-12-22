//! Encrypting files of any size in 64 KiB pieces.
//!
//! This is the STREAM construction (Hoang, Reyhanitabar, Rogaway, Vizár,
//! 2015) from the `aead-stream` crate, the same idea `age` uses. Every piece
//! is authenticated before any of it is handed out, pieces can't be
//! reordered, and a cut-off file is noticed.
//!
//! Every stream starts with a random 32-byte salt and gets its own key, so a
//! nonce can never repeat under the same key, whichever cipher is chosen.

use std::io::{self, Read, Write};

use aead_stream::{DecryptorBE32, EncryptorBE32};
use aes_gcm::Aes256Gcm;
use aes_gcm_siv::Aes256GcmSiv;
use chacha20poly1305::XChaCha20Poly1305;
use zeroize::{Zeroize, Zeroizing};

use crate::{
    Cipher, CryptoError, Key32, Result,
    keys::{expand, random_array},
};

/// Bytes of content in each piece.
pub const CHUNK: usize = 64 * 1024;
/// Authentication tag added to each piece.
pub const TAG: usize = 16;
/// Salt at the start of each stream.
pub const SALT: usize = 32;

/// Size of the encrypted form of `plain_len` bytes.
pub fn sealed_len(plain_len: u64) -> u64 {
    let chunks = plain_len.div_ceil(CHUNK as u64).max(1);
    SALT as u64 + plain_len + chunks * TAG as u64
}

macro_rules! engine {
    ($name:ident, $kind:ident, $next:ident, $last:ident) => {
        enum $name {
            XChaCha(Box<$kind<XChaCha20Poly1305>>),
            Gcm(Box<$kind<Aes256Gcm>>),
            GcmSiv(Box<$kind<Aes256GcmSiv>>),
        }

        impl $name {
            fn new(cipher: Cipher, key: &Key32, salt: &[u8; SALT], context: &[u8]) -> Self {
                let mut okm = Zeroizing::new([0u8; 32 + 19]);
                expand(
                    key.expose(),
                    salt,
                    &[b"hu-crypto/stream/v1", cipher.id().as_bytes(), context],
                    okm.as_mut_slice(),
                );
                let (k, n) = okm.split_at(32);
                let k: &[u8; 32] = k.try_into().expect("split at 32");
                let long: &[u8; 19] = n.try_into().expect("19 bytes remain");
                let short: &[u8; 7] = n[..7].try_into().expect("at least 7 bytes");
                match cipher {
                    Cipher::XChaCha20Poly1305 => {
                        Self::XChaCha(Box::new($kind::new(k.into(), long.into())))
                    }
                    Cipher::Aes256Gcm => Self::Gcm(Box::new($kind::new(k.into(), short.into()))),
                    Cipher::Aes256GcmSiv => {
                        Self::GcmSiv(Box::new($kind::new(k.into(), short.into())))
                    }
                }
            }

            fn next(&mut self, buf: &mut Vec<u8>) -> Result<()> {
                match self {
                    Self::XChaCha(s) => s.$next(&[], buf),
                    Self::Gcm(s) => s.$next(&[], buf),
                    Self::GcmSiv(s) => s.$next(&[], buf),
                }
                .map_err(|_| CryptoError::Rejected)
            }

            fn last(self, buf: &mut Vec<u8>) -> Result<()> {
                match self {
                    Self::XChaCha(s) => s.$last(&[], buf),
                    Self::Gcm(s) => s.$last(&[], buf),
                    Self::GcmSiv(s) => s.$last(&[], buf),
                }
                .map_err(|_| CryptoError::Rejected)
            }
        }
    };
}

engine!(Sealer, EncryptorBE32, encrypt_next_in_place, encrypt_last_in_place);
engine!(Opener, DecryptorBE32, decrypt_next_in_place, decrypt_last_in_place);

fn to_io(err: CryptoError) -> io::Error {
    let kind = match err {
        CryptoError::Truncated => io::ErrorKind::UnexpectedEof,
        _ => io::ErrorKind::InvalidData,
    };
    io::Error::new(kind, err)
}

/// Encrypts what is written to it. Call [`SealWriter::finish`] at the end;
/// a stream that is dropped without it can't be opened.
pub struct SealWriter<W: Write> {
    inner: W,
    sealer: Sealer,
    buf: Zeroizing<Vec<u8>>,
}

impl<W: Write> SealWriter<W> {
    /// Starts a stream. `context` says what the stream is for (for example a
    /// file id) and has to match when it is opened.
    pub fn new(mut inner: W, cipher: Cipher, key: &Key32, context: &[u8]) -> io::Result<Self> {
        let salt: [u8; SALT] = random_array().map_err(to_io)?;
        inner.write_all(&salt)?;
        Ok(Self {
            inner,
            sealer: Sealer::new(cipher, key, &salt, context),
            buf: Zeroizing::new(Vec::with_capacity(CHUNK + TAG)),
        })
    }

    /// Writes the final piece and gives back the inner writer.
    pub fn finish(mut self) -> io::Result<W> {
        self.sealer.last(&mut self.buf).map_err(to_io)?;
        self.inner.write_all(&self.buf)?;
        self.inner.flush()?;
        Ok(self.inner)
    }

    /// The writer underneath.
    pub fn get_ref(&self) -> &W {
        &self.inner
    }
}

impl<W: Write> Write for SealWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        // A full buffer is only sent once more data shows up, because the
        // final piece has to be marked as final.
        if self.buf.len() == CHUNK && !data.is_empty() {
            self.sealer.next(&mut self.buf).map_err(to_io)?;
            self.inner.write_all(&self.buf)?;
            self.buf.clear();
        }
        let n = data.len().min(CHUNK - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        // Pieces have a fixed size, so a partial one can't be flushed early.
        self.inner.flush()
    }
}

/// Decrypts a stream made by [`SealWriter`]. Only bytes that passed the
/// authenticity check are ever returned, but a cut-off file is only noticed
/// at its end, so don't act on the content before reading reports the end.
pub struct OpenReader<R: Read> {
    inner: R,
    opener: Option<Opener>,
    /// Decrypted piece and how much of it was already read.
    plain: Zeroizing<Vec<u8>>,
    pos: usize,
    /// One byte read ahead, to know whether the current piece is the last.
    peeked: Option<u8>,
    first: bool,
    /// Set once something is wrong, so that every later read fails too.
    failed: Option<CryptoError>,
}

impl<R: Read> OpenReader<R> {
    /// Opens a stream. `cipher`, `key` and `context` must match the ones it
    /// was made with.
    pub fn new(mut inner: R, cipher: Cipher, key: &Key32, context: &[u8]) -> io::Result<Self> {
        let mut salt = [0; SALT];
        inner.read_exact(&mut salt).map_err(cut_short)?;
        Ok(Self {
            inner,
            opener: Some(Opener::new(cipher, key, &salt, context)),
            plain: Zeroizing::new(Vec::with_capacity(CHUNK + TAG)),
            pos: 0,
            peeked: None,
            first: true,
            failed: None,
        })
    }

    fn next_piece(&mut self) -> io::Result<()> {
        let Some(opener) = self.opener.as_mut() else {
            return Ok(());
        };
        self.plain.clear();
        self.pos = 0;
        self.plain.extend(self.peeked.take());
        let want = CHUNK + TAG - self.plain.len();
        (&mut self.inner)
            .take(want as u64)
            .read_to_end(&mut self.plain)?;

        if self.plain.len() == CHUNK + TAG {
            let mut byte = [0; 1];
            if read_one(&mut self.inner, &mut byte)? {
                self.peeked = Some(byte[0]);
            }
        }

        let outcome = if self.peeked.is_some() {
            opener.next(&mut self.plain)
        } else {
            let opener = self.opener.take().expect("checked above");
            let short = self.plain.len() < CHUNK + TAG;
            let result = opener.last(&mut self.plain);
            // An empty final piece is only valid for an empty file.
            if result.is_ok() && self.plain.is_empty() && !self.first {
                Err(CryptoError::Rejected)
            } else if result.is_err() && short {
                // Most likely a cut-off file; damage looks the same.
                Err(CryptoError::Truncated)
            } else {
                result
            }
        };
        self.first = false;
        outcome.map_err(|err| {
            self.plain.zeroize();
            self.failed = Some(err.clone());
            to_io(err)
        })
    }
}

impl<R: Read> Read for OpenReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if let Some(err) = &self.failed {
            return Err(to_io(err.clone()));
        }
        if self.pos == self.plain.len() {
            self.next_piece()?;
        }
        let n = out.len().min(self.plain.len() - self.pos);
        out[..n].copy_from_slice(&self.plain[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn cut_short(err: io::Error) -> io::Error {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        to_io(CryptoError::Truncated)
    } else {
        err
    }
}

fn read_one(inner: &mut impl Read, byte: &mut [u8; 1]) -> io::Result<bool> {
    loop {
        match inner.read(byte) {
            Ok(n) => return Ok(n == 1),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Encrypts a small piece of data in memory.
pub fn seal(cipher: Cipher, key: &Key32, context: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
    let run = || -> io::Result<Vec<u8>> {
        let mut w = SealWriter::new(Vec::new(), cipher, key, context)?;
        w.write_all(plain)?;
        w.finish()
    };
    run().map_err(from_io)
}

/// Reverses [`seal`].
pub fn open(cipher: Cipher, key: &Key32, context: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(sealed.len()));
    OpenReader::new(sealed, cipher, key, context)
        .and_then(|mut r| r.read_to_end(&mut out))
        .map_err(from_io)?;
    Ok(out)
}

/// Recovers the [`CryptoError`] inside an [`io::Error`] made by this module.
pub fn from_io(err: io::Error) -> CryptoError {
    err.get_ref()
        .and_then(|inner| inner.downcast_ref::<CryptoError>())
        .cloned()
        .unwrap_or(CryptoError::Rejected)
}

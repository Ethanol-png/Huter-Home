//! Where setup keys live on PCs the owner trusts.
//!
//! An authenticator drive opens with the password *and* the setup key behind
//! the codes. The setup key is never on the drive; a trusted PC keeps it in
//! the system's own credential store (Credential Manager on Windows, Secret
//! Service on Linux, Keychain on macOS), locked to the signed-in user.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use hu_crypto::authenticator::SetupKey;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::{DriveId, Result, VaultError};

/// Wrong codes allowed before the waiting starts.
const FREE_TRIES: u32 = 5;
const LONGEST_WAIT: u64 = 15 * 60;

/// What a trusted PC remembers about one drive.
#[derive(Clone)]
pub struct TrustRecord {
    pub(crate) setup_key: SetupKey,
    /// The last code that was accepted, so it can't be used twice.
    pub(crate) last_step: Option<u64>,
    pub(crate) wrong_codes: u32,
    /// No code is checked before this time.
    pub(crate) retry_at: u64,
}

impl TrustRecord {
    pub(crate) fn new(setup_key: SetupKey, last_step: Option<u64>) -> Self {
        Self { setup_key, last_step, wrong_codes: 0, retry_at: 0 }
    }

    /// Checks a code, with a growing wait after repeated mistakes. The caller
    /// saves the record afterwards, whatever the outcome.
    pub(crate) fn check(&mut self, code: &str, now: u64) -> Result<u64> {
        if now < self.retry_at {
            // Never longer than the longest wait, even if the clock was moved.
            let wait_seconds = (self.retry_at - now).min(LONGEST_WAIT);
            self.retry_at = now + wait_seconds;
            return Err(VaultError::TooManyTries { wait_seconds });
        }
        self.setup_key
            .check_code(code, now, self.last_step)
            .inspect_err(|err| {
                if *err == hu_crypto::authenticator::CodeError::Wrong {
                    self.wrong_codes = self.wrong_codes.saturating_add(1);
                    if self.wrong_codes >= FREE_TRIES {
                        let doublings = (self.wrong_codes - FREE_TRIES).min(10);
                        self.retry_at = now + (30u64 << doublings).min(LONGEST_WAIT);
                    }
                }
            })
            .map_err(Into::into)
    }

    #[cfg_attr(not(feature = "os-trust-store"), allow(dead_code))]
    fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let stored = Stored {
            setup_key: self.setup_key.to_text().to_string(),
            last_step: self.last_step,
            wrong_codes: self.wrong_codes,
            retry_at: self.retry_at,
        };
        Zeroizing::new(serde_json::to_vec(&stored).expect("plain data"))
    }

    #[cfg_attr(not(feature = "os-trust-store"), allow(dead_code))]
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let stored: Stored = serde_json::from_slice(bytes).ok()?;
        Some(Self {
            setup_key: SetupKey::parse(&stored.setup_key).ok()?,
            last_step: stored.last_step,
            wrong_codes: stored.wrong_codes,
            retry_at: stored.retry_at,
        })
    }
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct Stored {
    setup_key: String,
    last_step: Option<u64>,
    wrong_codes: u32,
    retry_at: u64,
}

/// A place to keep setup keys, off the drive.
pub trait TrustStore {
    /// What this PC knows about a drive, if anything.
    fn load(&self, drive: DriveId) -> Result<Option<TrustRecord>>;
    /// Remembers a drive, or updates it.
    fn save(&self, drive: DriveId, record: &TrustRecord) -> Result<()>;
    /// Makes this PC a stranger to the drive again.
    fn forget(&self, drive: DriveId) -> Result<()>;
}

/// Remembers drives until the program ends. For tests, and for a PC that
/// should not be trusted.
#[derive(Default)]
pub struct MemoryTrustStore(Mutex<HashMap<DriveId, TrustRecord>>);

impl TrustStore for MemoryTrustStore {
    fn load(&self, drive: DriveId) -> Result<Option<TrustRecord>> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(map.get(&drive).cloned())
    }

    fn save(&self, drive: DriveId, record: &TrustRecord) -> Result<()> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.insert(drive, record.clone());
        Ok(())
    }

    fn forget(&self, drive: DriveId) -> Result<()> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.remove(&drive);
        Ok(())
    }
}

/// The system's credential store.
#[cfg(feature = "os-trust-store")]
#[derive(Default)]
pub struct OsTrustStore;

#[cfg(feature = "os-trust-store")]
impl OsTrustStore {
    fn entry(drive: DriveId) -> Result<keyring::Entry> {
        keyring::Entry::new("Huter Drive", &drive.to_string()).map_err(store_error)
    }
}

#[cfg(feature = "os-trust-store")]
fn store_error(err: keyring::Error) -> VaultError {
    // The error text names the platform problem and never the secret.
    VaultError::TrustStore(err.to_string())
}

#[cfg(feature = "os-trust-store")]
impl TrustStore for OsTrustStore {
    fn load(&self, drive: DriveId) -> Result<Option<TrustRecord>> {
        match Self::entry(drive)?.get_secret() {
            Ok(bytes) => Ok(TrustRecord::from_bytes(&Zeroizing::new(bytes))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(store_error(err)),
        }
    }

    fn save(&self, drive: DriveId, record: &TrustRecord) -> Result<()> {
        Self::entry(drive)?.set_secret(&record.to_bytes()).map_err(store_error)
    }

    fn forget(&self, drive: DriveId) -> Result<()> {
        match Self::entry(drive)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(store_error(err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_crypto::authenticator::CodeError;

    fn wrong_for(key: &SetupKey, now: u64) -> String {
        (0..).map(|n| format!("{n:06}")).find(|c| key.check_code(c, now, None).is_err()).unwrap()
    }

    #[test]
    fn guessing_codes_gets_slower_and_slower() {
        let key = SetupKey::generate().unwrap();
        let mut record = TrustRecord::new(key.clone(), None);
        let mut now = 1_800_000_000;
        let mut waits = Vec::new();
        for _ in 0..12 {
            let wrong = wrong_for(&key, now);
            assert!(matches!(record.check(&wrong, now), Err(VaultError::Code(CodeError::Wrong))));
            if let Err(VaultError::TooManyTries { wait_seconds }) =
                record.check(&key.code_at(now), now)
            {
                waits.push(wait_seconds);
                now += wait_seconds;
            }
        }
        assert_eq!(waits, [30, 60, 120, 240, 480, 900, 900, 900]);
        assert!(record.check(&key.code_at(now), now).is_ok());
    }

    #[test]
    fn moving_the_clock_back_cannot_lock_the_owner_out_for_long() {
        let key = SetupKey::generate().unwrap();
        let mut record = TrustRecord::new(key.clone(), None);
        record.retry_at = u64::MAX;
        let now = 1_800_000_000;
        assert!(record.check(&key.code_at(now), now).is_err());
        let later = now + LONGEST_WAIT;
        assert!(record.check(&key.code_at(later), later).is_ok());
    }

    #[test]
    fn records_read_back() {
        let record = TrustRecord::new(SetupKey::generate().unwrap(), Some(42));
        let back = TrustRecord::from_bytes(&record.to_bytes()).unwrap();
        assert_eq!(back.setup_key.expose(), record.setup_key.expose());
        assert_eq!(back.last_step, Some(42));
        assert!(TrustRecord::from_bytes(b"{}").is_none());
    }
}

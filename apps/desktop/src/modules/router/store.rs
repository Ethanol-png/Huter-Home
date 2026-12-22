//! Where this PC keeps its login for the router.

use std::sync::Mutex;

use hu_router::claim::Pairing;
use zeroize::Zeroizing;

use super::lock;
use crate::answer::{Answer, Problem};

pub trait Store: Send + Sync {
    fn load(&self) -> Answer<Option<Pairing>>;
    fn save(&self, pairing: &Pairing) -> Answer<()>;
    fn forget(&self) -> Answer<()>;
}

/// The system's own password store: Credential Manager on Windows, Secret
/// Service on Linux, Keychain on macOS. Locked to the signed-in user.
pub struct OsStore;

impl OsStore {
    fn entry() -> Answer<keyring::Entry> {
        keyring::Entry::new("Huter Router", "this PC").map_err(|error| problem(&error))
    }
}

/// The error text names the platform's problem and never the secret.
fn problem(error: &keyring::Error) -> Problem {
    Problem::new(
        "store",
        format!("The password store of this PC can't be used right now: {error}."),
    )
}

impl Store for OsStore {
    fn load(&self) -> Answer<Option<Pairing>> {
        let text = match Self::entry()?.get_password() {
            Ok(text) => Zeroizing::new(text),
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(error) => return Err(problem(&error)),
        };
        Pairing::from_secret_text(&text).map(Some).ok_or_else(|| {
            Problem::new(
                "store",
                "The saved login can't be read. Forget the router and add it again.",
            )
        })
    }

    fn save(&self, pairing: &Pairing) -> Answer<()> {
        Self::entry()?.set_password(&pairing.to_secret_text()).map_err(|error| problem(&error))
    }

    fn forget(&self) -> Answer<()> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(problem(&error)),
        }
    }
}

/// Remembers a router until the program ends. For tests.
#[derive(Default)]
pub struct MemoryStore(Mutex<Option<Pairing>>);

impl Store for MemoryStore {
    fn load(&self) -> Answer<Option<Pairing>> {
        Ok(lock(&self.0).clone())
    }

    fn save(&self, pairing: &Pairing) -> Answer<()> {
        *lock(&self.0) = Some(pairing.clone());
        Ok(())
    }

    fn forget(&self) -> Answer<()> {
        *lock(&self.0) = None;
        Ok(())
    }
}

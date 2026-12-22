//! Pretend DNS settings for tests, here and in other crates.

use std::sync::{Mutex, MutexGuard, PoisonError};

use hu_fix::Problem;

use crate::{Adapter, Dns, Servers};

pub struct Fake {
    adapters: Mutex<Vec<Adapter>>,
    encrypts: bool,
}

impl Default for Fake {
    /// A cable and a Wi-Fi adapter that use the router.
    fn default() -> Self {
        let automatic = |id: &str| Adapter {
            id: id.to_owned(),
            v4: Servers::default(),
            v6: Some(Servers::default()),
        };
        Self::new(vec![automatic("cable"), automatic("wifi")])
    }
}

impl Fake {
    pub fn new(adapters: Vec<Adapter>) -> Self {
        Self { adapters: Mutex::new(adapters), encrypts: true }
    }

    /// With `false` it is like Windows 10, which can't encrypt.
    #[must_use]
    pub fn encrypting(mut self, encrypts: bool) -> Self {
        self.encrypts = encrypts;
        self
    }

    pub fn now(&self) -> MutexGuard<'_, Vec<Adapter>> {
        self.adapters.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Dns for Fake {
    fn adapters(&self) -> Result<Vec<Adapter>, Problem> {
        Ok(self.now().clone())
    }

    fn set(&self, adapter: &Adapter) -> Result<(), Problem> {
        let mut now = self.now();
        let place = now.iter_mut().find(|current| current.id == adapter.id);
        *place.ok_or_else(|| Problem::failed("no such adapter"))? = adapter.clone();
        Ok(())
    }

    fn can_encrypt(&self) -> bool {
        self.encrypts
    }
}

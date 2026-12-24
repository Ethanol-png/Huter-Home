//! A pretend Defender for tests, here and in other crates.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use hu_fix::Problem;

use crate::{Defender, Protection, Settings};

pub struct Fake(Mutex<Settings>, AtomicBool, AtomicUsize);

impl Default for Fake {
    /// As on a new PC.
    fn default() -> Self {
        Self::new(Settings { in_use: true, real_time: true, cloud: 2, ..Settings::default() })
    }
}

impl Fake {
    pub fn new(settings: Settings) -> Self {
        Self(Mutex::new(settings), AtomicBool::new(false), AtomicUsize::new(0))
    }

    /// How many offline scans were asked for.
    pub fn offline_scans(&self) -> usize {
        self.2.load(Ordering::SeqCst)
    }

    /// Cuts the PC off from Microsoft, so that no new definitions arrive.
    pub fn go_offline(&self) {
        self.1.store(true, Ordering::Release);
    }

    pub fn now(&self) -> MutexGuard<'_, Settings> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Defender for Fake {
    fn settings(&self) -> Result<Settings, Problem> {
        Ok(self.now().clone())
    }

    fn set(&self, protection: Protection, value: u8) -> Result<(), Problem> {
        let mut now = self.now();
        match protection {
            Protection::RealTime => now.real_time = value != 0,
            Protection::Cloud => now.cloud = value,
            Protection::UnwantedApps => now.unwanted_apps = value,
            Protection::NetworkProtection => now.network_protection = value,
            Protection::RansomwareShield => now.ransomware_shield = value,
        }
        Ok(())
    }

    fn set_rule(&self, id: &str, action: u8) -> Result<(), Problem> {
        self.now().rules.insert(id.to_owned(), action);
        Ok(())
    }

    fn clear_rule(&self, id: &str) -> Result<(), Problem> {
        self.now().rules.remove(id);
        Ok(())
    }

    fn allow_app(&self, path: &str) -> Result<(), Problem> {
        self.now().allowed_apps.push(path.to_owned());
        Ok(())
    }

    fn forbid_app(&self, path: &str) -> Result<(), Problem> {
        self.now().allowed_apps.retain(|app| app != path);
        Ok(())
    }

    fn update_definitions(&self) -> Result<(), Problem> {
        if self.1.load(Ordering::Acquire) {
            // As Windows says it.
            return Err(Problem::failed("HRESULT Call failed with: 0x80041001"));
        }
        self.now().definitions_age = 0;
        Ok(())
    }

    fn offline_scan(&self) -> Result<(), Problem> {
        self.2.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

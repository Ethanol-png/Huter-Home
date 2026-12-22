//! A pretend PC for tests, here and in other crates.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hu_fix::{Problem, Tell};

use crate::{Data, Feature, Firewall, Place, Windows};

#[derive(Default)]
pub struct Fake(Mutex<Settings>);

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub values: BTreeMap<Place, Data>,
    pub firewall: Firewall,
    pub services: BTreeMap<String, u32>,
    pub features: BTreeMap<String, Feature>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            firewall: Firewall { public: true, private: true, work: true },
            services: BTreeMap::from([("wuauserv".to_owned(), 3)]),
            features: BTreeMap::from([("SMB1Protocol".to_owned(), Feature::Off)]),
        }
    }
}

impl Fake {
    /// Looks at the settings, or changes them.
    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Windows for Fake {
    fn value(&self, place: Place) -> Result<Option<Data>, Problem> {
        Ok(self.settings().values.get(&place).cloned())
    }

    fn set_value(&self, place: Place, data: Option<&Data>) -> Result<(), Problem> {
        let mut settings = self.settings();
        match data {
            Some(data) => settings.values.insert(place, data.clone()),
            None => settings.values.remove(&place),
        };
        Ok(())
    }

    fn firewall(&self) -> Result<Firewall, Problem> {
        Ok(self.settings().firewall)
    }

    fn set_firewall(&self, firewall: Firewall) -> Result<(), Problem> {
        self.settings().firewall = firewall;
        Ok(())
    }

    fn service_start(&self, service: &str) -> Result<u32, Problem> {
        self.settings().services.get(service).copied().ok_or(Problem::Unsupported)
    }

    fn set_service_start(&self, service: &str, start: u32) -> Result<(), Problem> {
        self.settings().services.insert(service.to_owned(), start);
        Ok(())
    }

    fn feature(&self, name: &str) -> Result<Feature, Problem> {
        self.settings().features.get(name).copied().ok_or(Problem::Unsupported)
    }

    fn set_feature(&self, name: &str, on: bool, tell: Tell<'_>) -> Result<(), Problem> {
        tell(Some(0.5));
        let mut settings = self.settings();
        let feature = settings.features.get_mut(name).ok_or(Problem::Unsupported)?;
        *feature = match (*feature, on) {
            (Feature::On | Feature::OffAfterRestart, true) => Feature::On,
            (Feature::Off | Feature::OnAfterRestart, false) => Feature::Off,
            (_, true) => Feature::OnAfterRestart,
            (_, false) => Feature::OffAfterRestart,
        };
        Ok(())
    }
}

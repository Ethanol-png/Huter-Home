//! A made-up PC for tests.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use hu_fix::Problem;
use hu_sysinfo::Hive;

use super::{Data, Store};

type Values = BTreeMap<(Hive, String, String), Data>;

#[derive(Default)]
pub struct Fake {
    values: Mutex<Values>,
    pub hosts: PathBuf,
}

impl Fake {
    #[must_use]
    pub fn with(self, hive: Hive, key: &str, name: &str, data: Data) -> Self {
        self.lock().insert((hive, key.to_lowercase(), name.to_owned()), data);
        self
    }

    pub fn get(&self, hive: Hive, key: &str, name: &str) -> Option<Data> {
        self.lock().get(&(hive, key.to_lowercase(), name.to_owned())).cloned()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Values> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Store for Fake {
    fn values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Data)>, Problem> {
        let key = key.to_lowercase();
        Ok(self
            .lock()
            .iter()
            .filter(|((h, k, _), _)| *h == hive && *k == key)
            .map(|((_, _, name), data)| (name.clone(), data.clone()))
            .collect())
    }

    fn set(&self, hive: Hive, key: &str, name: &str, data: Option<&Data>) -> Result<(), Problem> {
        let place = (hive, key.to_lowercase(), name.to_owned());
        match data {
            Some(data) => self.lock().insert(place, data.clone()),
            None => self.lock().remove(&place),
        };
        Ok(())
    }

    fn hosts(&self) -> Result<PathBuf, Problem> {
        Ok(self.hosts.clone())
    }
}

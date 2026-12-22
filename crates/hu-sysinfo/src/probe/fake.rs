//! A made-up PC for tests. Whatever it wasn't told about can't be read, so a
//! test fails if a check quietly depends on something it doesn't mention.

use std::collections::BTreeMap;
use std::time::SystemTime;

use super::{
    BatteryReport, DriveEncryption, EventXml, Hive, Probe, Read, ReadError, Row, Tpm, Value,
};

type Key = (Hive, String);

#[derive(Clone, Debug)]
pub struct Fake {
    registry: BTreeMap<Key, BTreeMap<String, Value>>,
    broken_keys: BTreeMap<Key, ReadError>,
    queries: BTreeMap<String, Read<Vec<Row>>>,
    events: BTreeMap<String, Read<Vec<EventXml>>>,
    encryption: BTreeMap<char, DriveEncryption>,
    drive_answers: BTreeMap<(u32, u32), Vec<u8>>,
    pub battery: Read<Option<BatteryReport>>,
    pub tpm: Read<Option<Tpm>>,
    pub memory_integrity: Read<bool>,
    pub dep: Read<bool>,
    pub last_update: Read<Option<SystemTime>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self {
            registry: BTreeMap::new(),
            broken_keys: BTreeMap::new(),
            queries: BTreeMap::new(),
            events: BTreeMap::new(),
            encryption: BTreeMap::new(),
            drive_answers: BTreeMap::new(),
            battery: Err(ReadError::Unsupported),
            tpm: Err(ReadError::Unsupported),
            memory_integrity: Err(ReadError::Unsupported),
            dep: Err(ReadError::Unsupported),
            last_update: Err(ReadError::Unsupported),
        }
    }
}

impl Fake {
    #[must_use]
    pub fn set(mut self, hive: Hive, key: &str, name: &str, value: impl Into<Value>) -> Self {
        self.registry
            .entry((hive, key.to_lowercase()))
            .or_default()
            .insert(name.to_owned(), value.into());
        self
    }

    /// Every read of this key fails.
    #[must_use]
    pub fn deny(mut self, hive: Hive, key: &str, error: ReadError) -> Self {
        self.broken_keys.insert((hive, key.to_lowercase()), error);
        self
    }

    /// Answers queries on this class. Without it they are `Unsupported`.
    #[must_use]
    pub fn class(mut self, class: &str, rows: Read<Vec<Row>>) -> Self {
        self.queries.insert(class.to_owned(), rows);
        self
    }

    #[must_use]
    pub fn log(mut self, log: &str, events: Read<Vec<EventXml>>) -> Self {
        self.events.insert(log.to_owned(), events);
        self
    }

    #[must_use]
    pub fn encrypted(mut self, drive: char, state: DriveEncryption) -> Self {
        self.encryption.insert(drive, state);
        self
    }

    /// What a drive says when asked for this property.
    #[must_use]
    pub fn drive_answer(mut self, drive: u32, property: u32, answer: Vec<u8>) -> Self {
        self.drive_answers.insert((drive, property), answer);
        self
    }

    fn key(&self, hive: Hive, key: &str) -> Read<Option<&BTreeMap<String, Value>>> {
        let key = (hive, key.to_lowercase());
        match self.broken_keys.get(&key) {
            Some(error) => Err(error.clone()),
            None => Ok(self.registry.get(&key)),
        }
    }
}

/// Builds a WMI object: `row([("Enabled", true.into())])`.
pub fn row<const N: usize>(properties: [(&str, Value); N]) -> Row {
    Row(properties.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

impl From<u32> for Value {
    fn from(number: u32) -> Self {
        Self::Number(number.into())
    }
}

impl From<bool> for Value {
    fn from(flag: bool) -> Self {
        Self::Bool(flag)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<Vec<u8>> for Value {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(bytes)
    }
}

impl Probe for Fake {
    fn value(&self, hive: Hive, key: &str, name: &str) -> Read<Option<Value>> {
        Ok(self.key(hive, key)?.and_then(|values| values.get(name)).cloned())
    }

    fn values(&self, hive: Hive, key: &str) -> Read<Option<BTreeMap<String, Value>>> {
        Ok(self.key(hive, key)?.cloned())
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Read<Option<Vec<String>>> {
        self.key(hive, key)?;
        let start = format!("{}\\", key.to_lowercase());
        let mut found: Vec<String> = self
            .registry
            .keys()
            .filter(|(other, _)| *other == hive)
            .filter_map(|(_, path)| path.strip_prefix(&start)?.split('\\').next())
            .map(str::to_owned)
            .collect();
        found.dedup();
        Ok((!found.is_empty()).then_some(found))
    }

    fn query(&self, _: &str, wql: &str) -> Read<Vec<Row>> {
        let mut words = wql.split_whitespace();
        let class = words.by_ref().skip_while(|word| !word.eq_ignore_ascii_case("from")).nth(1);
        self.queries.get(class.unwrap_or_default()).cloned().unwrap_or(Err(ReadError::Unsupported))
    }

    fn tpm(&self) -> Read<Option<Tpm>> {
        self.tpm.clone()
    }

    fn drive_encryption(&self, drive: char) -> Read<DriveEncryption> {
        self.encryption.get(&drive).copied().ok_or(ReadError::Unsupported)
    }

    fn drive_property(&self, drive: u32, query: &[u8], _: usize) -> Read<Vec<u8>> {
        let property = query.first_chunk().map(|bytes| u32::from_le_bytes(*bytes));
        let answer = property.and_then(|property| self.drive_answers.get(&(drive, property)));
        answer.cloned().ok_or(ReadError::Unsupported)
    }

    fn battery(&self) -> Read<Option<BatteryReport>> {
        self.battery.clone()
    }

    fn memory_integrity_running(&self) -> Read<bool> {
        self.memory_integrity.clone()
    }

    fn dep_enabled(&self) -> Read<bool> {
        self.dep.clone()
    }

    fn last_update(&self) -> Read<Option<SystemTime>> {
        self.last_update.clone()
    }

    fn events(&self, log: &str, _: &str, count: usize) -> Read<Vec<EventXml>> {
        let mut events = self.events.get(log).cloned().unwrap_or(Err(ReadError::Unsupported))?;
        events.truncate(count);
        Ok(events)
    }
}

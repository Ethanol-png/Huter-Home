//! Reading Windows' settings.
//!
//! Every reader tells three cases apart, because they mean different things to
//! a security check: the value, "Windows has no such setting" (`Ok(None)`,
//! usually meaning the default applies) and "couldn't look" (`Err`), which a
//! check must report as unknown and never as good.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

pub mod fake;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{failure, use_com};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("Windows only shows this to an administrator")]
    Denied,
    #[error("this system doesn't have it")]
    Unsupported,
    #[error("Windows gave an unexpected answer: {0}")]
    Failed(String),
}

pub type Read<T> = Result<T, ReadError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

/// A registry value or a WMI property.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Bool(bool),
    Number(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
    List(Vec<Value>),
}

/// One object from a WMI query.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row(pub BTreeMap<String, Value>);

impl Row {
    /// Whole numbers. Windows hands out some 64-bit ones as text.
    pub fn number(&self, name: &str) -> Option<i64> {
        match self.0.get(name)? {
            Value::Number(number) => Some(*number),
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        match self.0.get(name)? {
            Value::Bool(flag) => Some(*flag),
            _ => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.0.get(name)? {
            Value::Text(text) => Some(text.trim()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tpm {
    V1,
    V2,
}

/// Windows' own words for a drive's BitLocker or device encryption state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveEncryption {
    On,
    Off,
    Encrypting,
    Decrypting,
    Suspended,
    Locked,
    NotEncryptable,
    WaitingForActivation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charging {
    Charging,
    Discharging,
    /// Plugged in, and full or held at a limit.
    Idle,
}

/// All batteries of a PC together, in milliwatt-hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryReport {
    /// What it held when new.
    pub design: Option<u32>,
    /// What it holds now when full.
    pub full: Option<u32>,
    pub left: Option<u32>,
    pub charging: Charging,
}

/// One entry from an event log, as XML.
pub type EventXml = String;

/// Read-only access to one PC. Real PCs use [`this_pc`], tests [`fake::Fake`].
pub trait Probe: Send + Sync {
    fn value(&self, hive: Hive, key: &str, name: &str) -> Read<Option<Value>>;
    fn values(&self, hive: Hive, key: &str) -> Read<Option<BTreeMap<String, Value>>>;
    fn subkeys(&self, hive: Hive, key: &str) -> Read<Option<Vec<String>>>;

    /// Runs a WQL query. A namespace that doesn't exist is `Unsupported`.
    fn query(&self, namespace: &str, wql: &str) -> Read<Vec<Row>>;

    /// `None` means the PC has no TPM.
    fn tpm(&self) -> Read<Option<Tpm>>;
    /// `drive` is a letter such as `C`.
    fn drive_encryption(&self, drive: char) -> Read<DriveEncryption>;
    /// Whether Memory integrity is running, not just switched on in settings.
    fn memory_integrity_running(&self) -> Read<bool>;
    /// Whether data execution prevention can't be off for Windows itself.
    fn dep_enabled(&self) -> Read<bool>;
    /// When Windows Update last installed something.
    fn last_update(&self) -> Read<Option<SystemTime>>;
    /// The newest `count` entries of an event log that match an XPath filter.
    fn events(&self, log: &str, filter: &str, count: usize) -> Read<Vec<EventXml>>;

    /// Asks a drive about itself with `IOCTL_STORAGE_QUERY_PROPERTY`, which only
    /// reads. `query` is a `STORAGE_PROPERTY_QUERY`, and the answer has at most
    /// `length` bytes.
    fn drive_property(&self, _drive: u32, _query: &[u8], _length: usize) -> Read<Vec<u8>> {
        Err(ReadError::Unsupported)
    }
    /// `None` means the PC has no battery.
    fn battery(&self) -> Read<Option<BatteryReport>> {
        Err(ReadError::Unsupported)
    }

    fn number(&self, hive: Hive, key: &str, name: &str) -> Read<Option<u32>> {
        match self.value(hive, key, name)? {
            None => Ok(None),
            Some(Value::Number(number)) => Ok(u32::try_from(number).ok()),
            Some(other) => Err(ReadError::Failed(format!("{name} is {other:?}, not a number"))),
        }
    }

    fn text(&self, hive: Hive, key: &str, name: &str) -> Read<Option<String>> {
        match self.value(hive, key, name)? {
            None => Ok(None),
            Some(Value::Text(text)) => Ok(Some(text)),
            Some(other) => Err(ReadError::Failed(format!("{name} is {other:?}, not text"))),
        }
    }
}

/// The PC this program runs on. Outside Windows every read is `Unsupported`.
pub fn this_pc() -> Arc<dyn Probe> {
    #[cfg(windows)]
    return Arc::new(windows::ThisPc);
    #[cfg(not(windows))]
    Arc::new(NotWindows)
}

#[cfg(not(windows))]
struct NotWindows;

#[cfg(not(windows))]
impl Probe for NotWindows {
    fn value(&self, _: Hive, _: &str, _: &str) -> Read<Option<Value>> {
        Err(ReadError::Unsupported)
    }
    fn values(&self, _: Hive, _: &str) -> Read<Option<BTreeMap<String, Value>>> {
        Err(ReadError::Unsupported)
    }
    fn subkeys(&self, _: Hive, _: &str) -> Read<Option<Vec<String>>> {
        Err(ReadError::Unsupported)
    }
    fn query(&self, _: &str, _: &str) -> Read<Vec<Row>> {
        Err(ReadError::Unsupported)
    }
    fn tpm(&self) -> Read<Option<Tpm>> {
        Err(ReadError::Unsupported)
    }
    fn drive_encryption(&self, _: char) -> Read<DriveEncryption> {
        Err(ReadError::Unsupported)
    }
    fn memory_integrity_running(&self) -> Read<bool> {
        Err(ReadError::Unsupported)
    }
    fn dep_enabled(&self) -> Read<bool> {
        Err(ReadError::Unsupported)
    }
    fn last_update(&self) -> Read<Option<SystemTime>> {
        Err(ReadError::Unsupported)
    }
    fn events(&self, _: &str, _: &str, _: usize) -> Read<Vec<EventXml>> {
        Err(ReadError::Unsupported)
    }
}

/// The text of `<Data Name='name'>…</Data>` in an event.
pub fn event_data(xml: &str, name: &str) -> Option<String> {
    let start = ['\'', '"'].iter().find_map(|quote| {
        let tag = format!("<Data Name={quote}{name}{quote}>");
        xml.find(&tag).map(|at| at + tag.len())
    })?;
    let text = &xml[start..];
    let text = &text[..text.find("</Data>")?];
    Some(
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            // Last, so that "&amp;lt;" comes out as "&lt;".
            .replace("&amp;", "&"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_may_arrive_as_text() {
        let row = Row(BTreeMap::from([
            ("Size".to_owned(), Value::Text("512110190592".to_owned())),
            ("On".to_owned(), Value::Bool(true)),
        ]));
        assert_eq!(row.number("Size"), Some(512_110_190_592));
        assert_eq!(row.number("On"), None);
        assert_eq!(row.flag("On"), Some(true));
        assert_eq!(row.number("Missing"), None);
    }

    #[test]
    fn event_fields_are_unescaped_once() {
        let xml = "<Event><EventData><Data Name='BootTime'>41250</Data>\
                   <Data Name=\"Name\">A&amp;lt;B &amp; C</Data></EventData></Event>";
        assert_eq!(event_data(xml, "BootTime").as_deref(), Some("41250"));
        assert_eq!(event_data(xml, "Name").as_deref(), Some("A&lt;B & C"));
        assert_eq!(event_data(xml, "Nothing"), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_say_so() {
        assert_eq!(this_pc().tpm(), Err(ReadError::Unsupported));
    }
}

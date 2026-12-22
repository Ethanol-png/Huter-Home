use std::sync::Arc;

use hu_fix::{Problem, Tell};
use serde::{Deserialize, Serialize};

use crate::{Feature, Firewall};

mod answers;
#[cfg(windows)]
mod dism;
#[cfg(windows)]
mod this_pc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

/// Where a value is in the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub hive: Hive,
    pub key: &'static str,
    pub name: &'static str,
}

/// What a registry value holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Data {
    Number(u32),
    Text(String),
    /// Any other kind, kept as it is so that it can be put back.
    Other {
        kind: u32,
        bytes: Vec<u8>,
    },
}

/// The settings of one PC. Real ones use [`this_pc`], tests
/// [`fake::Fake`](crate::fake::Fake).
pub trait Windows: Send + Sync {
    /// `None` if there is no such value, which usually means Windows' default.
    fn value(&self, place: Place) -> Result<Option<Data>, Problem>;
    /// `None` removes the value.
    fn set_value(&self, place: Place, data: Option<&Data>) -> Result<(), Problem>;

    fn firewall(&self) -> Result<Firewall, Problem>;
    fn set_firewall(&self, firewall: Firewall) -> Result<(), Problem>;

    /// 2 is automatic, 3 is "when something needs it" and 4 is disabled.
    fn service_start(&self, service: &str) -> Result<u32, Problem>;
    fn set_service_start(&self, service: &str, start: u32) -> Result<(), Problem>;

    /// An optional part of Windows. Takes a few seconds.
    fn feature(&self, name: &str) -> Result<Feature, Problem>;
    /// Can take minutes.
    fn set_feature(&self, name: &str, on: bool, tell: Tell<'_>) -> Result<(), Problem>;
}

/// The PC this program runs on. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Windows> {
    #[cfg(windows)]
    return Arc::new(this_pc::ThisPc);
    #[cfg(not(windows))]
    Arc::new(NotWindows)
}

#[cfg(not(windows))]
struct NotWindows;

#[cfg(not(windows))]
impl Windows for NotWindows {
    fn value(&self, _: Place) -> Result<Option<Data>, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_value(&self, _: Place, _: Option<&Data>) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn firewall(&self) -> Result<Firewall, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_firewall(&self, _: Firewall) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn service_start(&self, _: &str) -> Result<u32, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_service_start(&self, _: &str, _: u32) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn feature(&self, _: &str) -> Result<Feature, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_feature(&self, _: &str, _: bool, _: Tell<'_>) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
}

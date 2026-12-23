//! What the removal reads and writes. Real PCs use [`this_pc`], tests
//! [`fake::Fake`].

use std::path::PathBuf;
use std::sync::Arc;

use hu_fix::Problem;
use hu_sysinfo::Hive;
use serde::{Deserialize, Serialize};

pub mod fake;
#[cfg(windows)]
mod this_pc;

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

pub trait Store: Send + Sync {
    /// Every value of a key. A missing key has none.
    fn values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Data)>, Problem>;
    /// `None` removes the value.
    fn set(&self, hive: Hive, key: &str, name: &str, data: Option<&Data>) -> Result<(), Problem>;
    fn hosts(&self) -> Result<PathBuf, Problem>;
}

/// The PC this program runs on. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Store> {
    #[cfg(windows)]
    return Arc::new(this_pc::ThisPc);
    #[cfg(not(windows))]
    Arc::new(NotWindows)
}

#[cfg(not(windows))]
struct NotWindows;

#[cfg(not(windows))]
impl Store for NotWindows {
    fn values(&self, _: Hive, _: &str) -> Result<Vec<(String, Data)>, Problem> {
        Err(Problem::Unsupported)
    }
    fn set(&self, _: Hive, _: &str, _: &str, _: Option<&Data>) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn hosts(&self) -> Result<PathBuf, Problem> {
        Err(Problem::Unsupported)
    }
}

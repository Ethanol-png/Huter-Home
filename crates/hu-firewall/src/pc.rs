use std::path::Path;
use std::sync::Arc;

use hu_fix::Problem;
use serde::{Deserialize, Serialize};

use crate::Rule;

#[cfg(windows)]
mod windows;

/// How Windows treats a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, export_to = "network/", rename = "NetworkKind")
)]
pub enum Kind {
    /// Others on it can't be trusted. Windows hides this PC.
    Public,
    /// Home. Devices may find this PC.
    Private,
    /// Run by an employer or school. It can't be changed here.
    Work,
}

/// A network this PC is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Network {
    /// Windows' own id for it, without braces.
    pub id: String,
    pub name: String,
    pub kind: Kind,
}

/// Something that is on or off for each kind of network.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    pub public: bool,
    pub private: bool,
    pub work: bool,
}

/// What the actions need from Windows. Tests use [`crate::fake::FakePc`].
pub trait Pc: Send + Sync {
    /// Hüter's own rules, and no others.
    fn rules(&self) -> Result<Vec<Rule>, Problem>;
    fn add(&self, rule: &Rule) -> Result<(), Problem>;
    /// Removes a rule of Hüter's. Refuses if anything else has that name.
    fn remove(&self, name: &str) -> Result<(), Problem>;

    /// Where every incoming connection is refused, whatever the rules say.
    fn refuses_all(&self) -> Result<Profiles, Problem>;
    fn set_refuses_all(&self, on: Profiles) -> Result<(), Problem>;

    /// The networks this PC is on right now.
    fn networks(&self) -> Result<Vec<Network>, Problem>;
    /// Nothing if Windows no longer knows the network.
    fn kind(&self, id: &str) -> Result<Option<Kind>, Problem>;
    fn set_kind(&self, id: &str, kind: Kind) -> Result<(), Problem>;

    /// Whether the firewall lets others connect to a program on a port, on the
    /// network this PC is on now. Nothing if Windows can't say.
    fn lets_in(&self, app: &Path, port: u16) -> Result<Option<bool>, Problem>;
}

/// The PC this program runs on. Outside Windows everything is `Unsupported`.
pub fn this_pc() -> Arc<dyn Pc> {
    #[cfg(windows)]
    return Arc::new(windows::ThisPc);
    #[cfg(not(windows))]
    Arc::new(NotWindows)
}

#[cfg(not(windows))]
struct NotWindows;

#[cfg(not(windows))]
impl Pc for NotWindows {
    fn rules(&self) -> Result<Vec<Rule>, Problem> {
        Err(Problem::Unsupported)
    }
    fn add(&self, _: &Rule) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn remove(&self, _: &str) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn refuses_all(&self) -> Result<Profiles, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_refuses_all(&self, _: Profiles) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn networks(&self) -> Result<Vec<Network>, Problem> {
        Err(Problem::Unsupported)
    }
    fn kind(&self, _: &str) -> Result<Option<Kind>, Problem> {
        Err(Problem::Unsupported)
    }
    fn set_kind(&self, _: &str, _: Kind) -> Result<(), Problem> {
        Err(Problem::Unsupported)
    }
    fn lets_in(&self, _: &Path, _: u16) -> Result<Option<bool>, Problem> {
        Err(Problem::Unsupported)
    }
}

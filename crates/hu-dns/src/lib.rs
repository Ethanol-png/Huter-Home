//! Safe DNS.
//!
//! Before a PC can open a site it asks a DNS server for the site's address.
//! Usually that is the router, which passes the question on to the internet
//! provider in the open. A provider from [`Provider`] can block dangerous sites
//! for every app at once, and the question travels encrypted where Windows can
//! do that (Windows 11).
//!
//! It also means that this provider sees which sites are looked up, instead of
//! the internet provider. The screen has to say so.
//!
//! [`UseProvider`] is the action, [`Overview`] shows what is set now, and both run
//! in the service. Other crates can use [`actions`] as it is.

pub mod fake;
mod provider;
mod this_pc;

use std::sync::Arc;

use hu_core::{Risk, TextRef};
use hu_fix::{About, Action, Actions, Approval, Look, Problem, Reach};
use serde::{Deserialize, Serialize};

pub use provider::Provider;
pub use this_pc::this_pc;

/// Which DNS servers one network adapter uses, for one version of the internet
/// protocol.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Servers {
    /// Empty means "whatever the network says", which is the router.
    pub addresses: Vec<String>,
    /// For servers that are asked over an encrypted connection.
    #[serde(default)]
    pub encrypted: Vec<Encrypted>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encrypted {
    /// The position in `addresses`.
    pub server: u32,
    /// The web address of the encrypted service.
    pub template: String,
    /// Windows' own flags, kept so that they can be put back.
    pub flags: u64,
}

/// A network adapter of this PC: a cable or a Wi-Fi one, whether it is in use or
/// not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adapter {
    pub id: String,
    pub v4: Servers,
    /// `None` if this adapter doesn't speak IPv6, so there is nothing to set.
    pub v6: Option<Servers>,
}

/// The DNS settings of one PC. The real ones are [`this_pc`], tests use
/// [`fake::Fake`].
pub trait Dns: Send + Sync {
    fn adapters(&self) -> Result<Vec<Adapter>, Problem>;
    /// Gives an adapter these settings.
    fn set(&self, adapter: &Adapter) -> Result<(), Problem>;
    /// Whether this version of Windows can ask over an encrypted connection.
    fn can_encrypt(&self) -> bool;
}

/// Everything in this crate, for the service.
pub fn actions(dns: &Arc<dyn Dns>) -> Actions {
    Actions::new().with(UseProvider(Arc::clone(dns))).with_look(Overview(Arc::clone(dns)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichProvider {
    pub provider: Provider,
}

/// Makes every network adapter use one provider.
pub struct UseProvider(pub Arc<dyn Dns>);

/// The adapters before and after.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Adapters(Vec<Adapter>);

/// An adapter that was unplugged in the meantime makes no difference worth
/// undoing, so only those that are in both count.
impl PartialEq for Adapters {
    fn eq(&self, other: &Self) -> bool {
        self.0.iter().all(|a| other.0.iter().all(|b| a.id != b.id || a == b))
    }
}

impl Action for UseProvider {
    const NAME: &'static str = "dns.use-provider";
    const REACH: Reach = Reach::Pc;
    type Params = WhichProvider;
    type State = Adapters;

    fn about(&self, params: &WhichProvider) -> Result<About, Problem> {
        let done = match params.provider.name() {
            Some(name) => TextRef::new("dns.done.provider").with("provider", name),
            None => TextRef::new("dns.done.automatic"),
        };
        Ok(About {
            // Names of devices at home or at work may stop working.
            risk: Risk::Medium,
            approval: if params.provider.blocks_dangerous_sites() {
                Approval::ToUndo
            } else {
                Approval::Always
            },
            ..About::protective(done)
        })
    }

    fn read(&self, _: &WhichProvider) -> Result<Adapters, Problem> {
        let adapters = self.0.adapters()?;
        if adapters.is_empty() { Err(Problem::Unsupported) } else { Ok(Adapters(adapters)) }
    }

    fn is_done(&self, params: &WhichProvider, now: &Adapters) -> bool {
        now.0.iter().all(|adapter| params.provider.is_set(adapter, self.0.can_encrypt()))
    }

    fn apply(&self, params: &WhichProvider, before: &Adapters) -> Result<(), Problem> {
        let encrypt = self.0.can_encrypt();
        for adapter in &before.0 {
            if !params.provider.is_set(adapter, encrypt) {
                let mut wanted = params.provider.settings(&adapter.id, encrypt);
                wanted.v6 = adapter.v6.as_ref().and(wanted.v6);
                self.0.set(&wanted)?;
            }
        }
        Ok(())
    }

    fn restore(&self, _: &WhichProvider, before: &Adapters) -> Result<(), Problem> {
        let now = self.0.adapters()?;
        for adapter in &before.0 {
            if now.iter().any(|current| current.id == adapter.id && current != adapter) {
                self.0.set(adapter)?;
            }
        }
        Ok(())
    }
}

/// What the PC uses now.
pub struct Overview(pub Arc<dyn Dns>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "dns/"))]
pub struct State {
    /// `None` if the adapters use servers that aren't on Hüter's list, or not all
    /// the same.
    pub provider: Option<Provider>,
    /// The servers that aren't on the list.
    pub other_servers: Vec<String>,
    pub can_encrypt: bool,
}

impl Look for Overview {
    const NAME: &'static str = "dns.overview";
    type Params = ();
    type Answer = State;

    fn look(&self, (): &()) -> Result<State, Problem> {
        let adapters = self.0.adapters()?;
        let is_set = |provider: &Provider| {
            !adapters.is_empty() && adapters.iter().all(|adapter| provider.is_set(adapter, false))
        };
        let provider = Provider::ALL.iter().copied().find(is_set);
        let mut other_servers: Vec<String> = if provider.is_some() {
            Vec::new()
        } else {
            adapters
                .iter()
                .flat_map(|adapter| std::iter::once(&adapter.v4).chain(&adapter.v6))
                .flat_map(|servers| servers.addresses.clone())
                .collect()
        };
        other_servers.sort();
        other_servers.dedup();
        Ok(State { provider, other_servers, can_encrypt: self.0.can_encrypt() })
    }
}

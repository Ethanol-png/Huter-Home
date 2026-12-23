//! The Hüter agent on the router, as typed calls.
//!
//! The agent is a small package of scripts on top of standard OpenWrt. Its API
//! is described in `docs/formats/router-agent-api.md`.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::bundle::{Bundle, Category, Problem, RouterFacts};
use crate::client::{Address, Client, ClientError};
use crate::device::RouterIdentity;

pub const API: u32 = 1;
/// How long a change waits for "keep" before the router goes back by itself.
pub const DEFAULT_SECONDS: u32 = 90;

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error("the agent on the router speaks version {0}, Hüter needs {API}")]
    OtherVersion(u32),
    #[error("another change is still waiting to be kept")]
    Busy,
    #[error("the router already has these settings")]
    NothingToChange,
    #[error("the router doesn't accept these settings")]
    Refused(Vec<Problem>),
    #[error("the router can't promise a way back right now, so nothing was changed")]
    NoWayBack,
    #[error("that backup is not on the router any more")]
    NoBackup,
    #[error("the change cut the connection, so the router went back to the old settings")]
    WentBack,
    #[error(
        "the router couldn't install WireGuard; it needs a working internet connection and some free space"
    )]
    VpnInstall,
    #[error("the router said {0:?}")]
    Other(String),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Info {
    pub api: u32,
    pub board: Board,
    pub capabilities: Capabilities,
    #[serde(default)]
    pub radios: Vec<Radio>,
    #[serde(default)]
    pub ports: Vec<String>,
    #[serde(default)]
    pub lan: Option<String>,
    pub internet: Internet,
    #[serde(default)]
    pub vpn_public_key: Option<String>,
    /// `running` or `failed` while, or after, WireGuard was being installed.
    #[serde(default)]
    pub vpn_install: Option<String>,
    #[serde(default)]
    pub pending: Option<Pending>,
    #[serde(default)]
    pub last_change: Option<LastChange>,
    /// `None` when the router's package is too old to block anything.
    #[serde(default)]
    pub blocklist: Option<Blocklist>,
    /// Missing when nobody has kinds of sites blocked.
    #[serde(default)]
    pub family: Option<FamilyStatus>,
}

/// Whether the blocking of kinds of sites is really in force.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct FamilyStatus {
    pub active: bool,
    /// Lists that have not been downloaded yet.
    #[serde(default)]
    pub waiting: Vec<Category>,
    pub short_of_memory: bool,
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub checked_at: Option<i64>,
}

/// The blocking of known criminal networks.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Blocklist {
    pub on: bool,
    /// Whether the firewall really has a list loaded.
    pub active: bool,
    /// How many networks the router's copy lists.
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub entries: Option<u32>,
    /// When the router last got a good list, in seconds since 1970.
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub checked_at: Option<u64>,
    /// Connections stopped since the firewall last started.
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub blocked: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Board {
    pub name: String,
    pub model: String,
    #[serde(default)]
    pub hostname: Option<String>,
    pub filesystem: String,
    pub efi: bool,
    pub target: String,
    pub version: String,
    pub revision: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Capabilities {
    #[serde(default)]
    pub wifi: bool,
    #[serde(default)]
    pub wireguard: bool,
    #[serde(default)]
    pub encrypted_dns: bool,
    #[serde(default)]
    pub upnp: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Radio {
    pub name: String,
    pub band: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Internet {
    pub up: bool,
    #[serde(default)]
    pub address: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Pending {
    pub id: u32,
    pub seconds_left: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LastChange {
    #[serde(default)]
    pub id: Option<u32>,
    /// `kept`, `went-back` or `failed`.
    pub result: String,
    /// Why it went back: `no-answer`, `restart` or `error`.
    #[serde(default)]
    pub why: Option<String>,
}

impl Info {
    pub fn identity(&self) -> RouterIdentity {
        RouterIdentity {
            board: self.board.name.clone(),
            model: self.board.model.clone(),
            target: self.board.target.clone(),
            version: self.board.version.clone(),
            revision: self.board.revision.clone(),
            filesystem: self.board.filesystem.clone(),
            efi: Some(self.board.efi),
        }
    }

    pub fn facts(&self) -> RouterFacts {
        RouterFacts {
            lan: self.lan.clone().unwrap_or_default(),
            ports: self.ports.clone(),
            has_wifi: self.capabilities.wifi,
            wireguard: self.capabilities.wireguard,
            encrypted_dns: self.capabilities.encrypted_dns,
        }
    }
}

/// One setting that would change.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Change {
    /// The part of the bundle it belongs to, such as `networks.guest`.
    pub topic: String,
    /// `add`, `change` or `remove`.
    pub action: String,
    pub config: String,
    pub section: String,
    #[serde(default)]
    pub option: Option<String>,
    #[serde(default)]
    pub from: Value,
    #[serde(default)]
    pub to: Value,
}

/// A change that is in use but not kept yet.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Started {
    pub id: u32,
    pub seconds: u32,
    /// Where the router answers with the new settings. A change of the home
    /// network moves it.
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "RouterBackup"))]
pub struct Backup {
    pub id: u32,
    /// Seconds since 1970, by the router's clock.
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub at: i64,
    pub reason: String,
    #[serde(default)]
    pub topics: Vec<String>,
}

/// Something the security check on the router noticed.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Noticed {
    pub id: String,
    /// `urgent`, `attention` or `info`.
    pub risk: String,
    #[serde(default)]
    pub details: Value,
    /// The part of a bundle that would fix it.
    #[serde(default)]
    pub fix: Option<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct HomeDevice {
    pub mac: String,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// `home`, `guest` or `smart`.
    pub zone: String,
    pub online: bool,
    /// Whether the person has said "that one is mine".
    pub known: bool,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub first_seen: i64,
    pub private_address: bool,
    pub paused: bool,
    pub paused_by_hand: bool,
    #[serde(default)]
    pub bedtime: Option<Bedtime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Bedtime {
    /// `21:00`
    pub from: String,
    /// `07:00`, on the next day when it is earlier than `from`.
    pub to: String,
    /// The days it starts on: `sun`, `mon`...
    pub days: Vec<String>,
}

/// What to change about a device. Parts that are `None` stay as they are.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DeviceChange {
    pub mac: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bedtime: Option<BedtimeChange>,
}

#[derive(Debug, Clone)]
pub enum BedtimeChange {
    Set(Bedtime),
    Remove,
}

impl Serialize for BedtimeChange {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Set(b) => b.serialize(s),
            // ubus has no "null" for this, an empty table means none.
            Self::Remove => json!({}).serialize(s),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kept {
    Kept,
    /// The new settings have not been in use long enough to say.
    TooEarly,
    /// The router went back already, or it was another change.
    Gone,
}

/// Whether the change with this number is the one the router kept last.
fn was_kept(last: Option<&LastChange>, id: u32) -> bool {
    last.is_some_and(|c| c.id == Some(id) && c.result == "kept")
}

/// Answers are either the thing itself or `{"error": "...", "errors": [...]}`.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answer<T> {
    Refused {
        error: String,
        #[serde(default)]
        errors: Vec<Problem>,
    },
    Fine(T),
}

impl<T> Answer<T> {
    fn into_result(self) -> Result<T, AgentError> {
        match self {
            Self::Fine(value) => Ok(value),
            Self::Refused { error, errors } => Err(match error.as_str() {
                "invalid" => AgentError::Refused(errors),
                "busy" => AgentError::Busy,
                "no-change" => AgentError::NothingToChange,
                "no-timer" => AgentError::NoWayBack,
                "no-backup" => AgentError::NoBackup,
                _ => AgentError::Other(error),
            }),
        }
    }
}

#[derive(Debug)]
pub struct Agent {
    client: Client,
}

impl Agent {
    /// Fails when the router has no agent, or one from another age.
    pub fn connect(client: Client) -> Result<(Self, Info), AgentError> {
        let agent = Self { client };
        let info = agent.info()?;
        if info.api != API {
            return Err(AgentError::OtherVersion(info.api));
        }
        Ok((agent, info))
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn info(&self) -> Result<Info, AgentError> {
        Ok(self.client.call("hueter", "info", json!({}))?)
    }

    /// Has the router install WireGuard, and waits until it is back. `owner`
    /// is logged in with the main password, because this PC's own login may
    /// not install anything.
    pub fn add_vpn(&self, owner: &Client) -> Result<(), AgentError> {
        owner.call::<Value>("hueter", "add_vpn", json!({}))?;
        let until = Instant::now() + Duration::from_secs(600);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_secs(3));
            // The router restarts its networks at the end, so it may not
            // answer for a while.
            let Ok(info) = self.info() else { continue };
            match info.vpn_install.as_deref() {
                Some("failed") => break,
                None if info.capabilities.wireguard && info.internet.up => return Ok(()),
                _ => {}
            }
        }
        Err(AgentError::VpnInstall)
    }

    /// The settings that were kept last. `None` when Hüter has not set
    /// anything up yet.
    pub fn bundle(&self) -> Result<Option<Bundle>, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            bundle: Option<Bundle>,
        }
        Ok(self.client.call::<Reply>("hueter", "bundle", json!({}))?.bundle)
    }

    /// What [`Agent::apply`] would change. Changes nothing.
    pub fn plan(&self, bundle: &Bundle) -> Result<Vec<Change>, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            errors: Vec<Problem>,
            #[serde(default)]
            changes: Vec<Change>,
        }
        let reply: Reply = self.client.call("hueter", "plan", json!({ "bundle": bundle }))?;
        if reply.errors.is_empty() {
            Ok(reply.changes)
        } else {
            Err(AgentError::Refused(reply.errors))
        }
    }

    /// Saves a backup on the router, then uses the new settings. The router
    /// goes back by itself unless [`Agent::keep`] is called in time.
    pub fn apply(&self, bundle: &Bundle, seconds: u32) -> Result<Started, AgentError> {
        self.client
            .call::<Answer<Started>>(
                "hueter",
                "apply",
                json!({ "bundle": bundle, "seconds": seconds }),
            )?
            .into_result()
    }

    pub fn keep(&self, id: u32) -> Result<Kept, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            result: Kept,
        }
        Ok(self.client.call::<Reply>("hueter", "keep", json!({ "id": id }))?.result)
    }

    /// Goes back now instead of when the time is up.
    pub fn cancel(&self, id: u32) -> Result<bool, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            cancelled: bool,
        }
        Ok(self.client.call::<Reply>("hueter", "cancel", json!({ "id": id }))?.cancelled)
    }

    /// Waits until the router answers with the new settings, and keeps them. If
    /// it can't be reached any more, the router goes back by itself and this
    /// returns [`AgentError::WentBack`].
    ///
    /// Returns where the router is now. When a change moves it, this PC needs a
    /// new address as well, so the person may have to reconnect in the
    /// meantime.
    pub fn wait_and_keep(&self, started: &Started) -> Result<Address, AgentError> {
        let moved = started
            .address
            .as_deref()
            .and_then(|a| a.parse().ok())
            .filter(|ip| *ip != self.client.address().ip())
            .map(|ip| self.client.moved_to(ip))
            .transpose()?
            .map(|client| Self { client });

        // Going back takes the router a moment as well.
        let give_up = Instant::now() + Duration::from_secs(u64::from(started.seconds) + 45);
        while Instant::now() < give_up {
            std::thread::sleep(Duration::from_secs(1));
            for agent in moved.iter().chain([self]) {
                match agent.keep(started.id) {
                    Ok(Kept::Kept) => return Ok(agent.client.address()),
                    Ok(Kept::TooEarly) => break,
                    // "Gone" also means that an earlier "keep" arrived and
                    // only its answer got lost on the way.
                    Ok(Kept::Gone) => match agent.info() {
                        Ok(info) if was_kept(info.last_change.as_ref(), started.id) => {
                            return Ok(agent.client.address());
                        }
                        Ok(_) => return Err(AgentError::WentBack),
                        Err(_) => break,
                    },
                    Err(AgentError::Client(e)) if e.is_no_answer() => {}
                    // The web server restarts in the middle of some changes.
                    Err(AgentError::Client(
                        ClientError::Unreadable | ClientError::Failed { .. },
                    )) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Err(AgentError::WentBack)
    }

    pub fn backups(&self) -> Result<Vec<Backup>, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            backups: Vec<Backup>,
        }
        Ok(self.client.call::<Reply>("hueter", "backups", json!({}))?.backups)
    }

    /// Goes back to an older backup. This has its own backup and its own timer.
    pub fn restore(&self, id: u32, seconds: u32) -> Result<Started, AgentError> {
        self.client
            .call::<Answer<Started>>("hueter", "restore", json!({ "id": id, "seconds": seconds }))?
            .into_result()
    }

    pub fn audit(&self) -> Result<Vec<Noticed>, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            findings: Vec<Noticed>,
        }
        Ok(self.client.call::<Reply>("hueter", "audit", json!({}))?.findings)
    }

    pub fn devices(&self) -> Result<Vec<HomeDevice>, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            devices: Vec<HomeDevice>,
        }
        Ok(self.client.call::<Reply>("hueter", "devices", json!({}))?.devices)
    }

    /// Returns the old values of what was changed.
    pub fn set_device(&self, change: &DeviceChange) -> Result<Value, AgentError> {
        #[derive(Deserialize)]
        struct Reply {
            before: Value,
        }
        let reply: Answer<Reply> = self.client.call("hueter", "device_set", json!(change))?;
        Ok(reply.into_result()?.before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_which_field_is_wrong() {
        let answer: Answer<Started> = serde_json::from_value(json!({
            "error": "invalid", "errors": [{"at": "wifi.main.password", "code": "wifi-password"}]
        }))
        .unwrap();
        let Err(AgentError::Refused(problems)) = answer.into_result() else { panic!() };
        assert_eq!(problems[0].at, "wifi.main.password");
    }

    #[test]
    fn unchanged_parts_of_a_device_are_not_sent() {
        let change = DeviceChange { mac: "aa".into(), paused: Some(true), ..Default::default() };
        assert_eq!(serde_json::to_value(change).unwrap(), json!({"mac": "aa", "paused": true}));
        let remove = DeviceChange {
            mac: "aa".into(),
            bedtime: Some(BedtimeChange::Remove),
            ..Default::default()
        };
        assert_eq!(serde_json::to_value(remove).unwrap(), json!({"mac": "aa", "bedtime": {}}));
    }
}

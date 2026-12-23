//! Remembers the devices of each network, so that a new one stands out.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::net::Ipv4Addr;
use std::path::Path;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::{Kind, Seen};
use crate::{Home, Mac, plain};

/// A device on the list, online or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Device {
    pub mac: Mac,
    pub addresses: Vec<Ipv4Addr>,
    /// What the device calls itself.
    pub name: Option<String>,
    /// What the person calls it.
    pub own_name: Option<String>,
    pub model: Option<String>,
    pub maker: Option<String>,
    pub kind: Kind,
    pub this_pc: bool,
    /// Turned up after the first look at this network, and the person hasn't
    /// said yet that they know it.
    pub new: bool,
    /// Was there at the last look.
    pub online: bool,
    /// The address is made up, so the same device may come back as a new one.
    pub made_up_address: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub first_seen: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub last_seen: OffsetDateTime,
}

/// The saved list. Networks are told apart by their router.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    networks: BTreeMap<String, BTreeMap<Mac, Device>>,
}

#[derive(Debug, thiserror::Error)]
pub enum KnownError {
    #[error("the list of devices couldn't be read or saved: {0}")]
    File(#[from] io::Error),
    #[error("the list of devices is damaged: {0}")]
    Damaged(#[from] serde_json::Error),
}

impl Known {
    pub fn load(path: &Path) -> Result<Self, KnownError> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Writes a new file next to the old one first, so a crash can't leave half
    /// a list.
    pub fn save(&self, path: &Path) -> Result<(), KnownError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&new, path)?;
        Ok(())
    }

    /// The list for this network as of the last look.
    pub fn devices(&self, home: &Home) -> Vec<Device> {
        let mut list: Vec<Device> =
            self.networks.get(&key(home)).into_iter().flat_map(|n| n.values()).cloned().collect();
        list.sort_by_key(|d| {
            (!d.new, d.kind != Kind::Router, !d.this_pc, !d.online, d.addresses.first().copied())
        });
        list
    }

    /// Adds what a look around found, and returns the devices that weren't
    /// there before. The first look at a network finds everything for the first
    /// time, which isn't news.
    pub fn update(&mut self, home: &Home, seen: &[Seen], now: OffsetDateTime) -> Vec<Device> {
        let key = key(home);
        let first_look = !self.networks.contains_key(&key);
        let network = self.networks.entry(key).or_default();
        for device in network.values_mut() {
            device.online = false;
        }
        let mut new = Vec::new();
        for seen in seen {
            let unknown = !network.contains_key(&seen.mac);
            let device = network.entry(seen.mac).or_insert_with(|| Device {
                mac: seen.mac,
                addresses: Vec::new(),
                name: None,
                own_name: None,
                model: None,
                maker: None,
                kind: Kind::Unknown,
                this_pc: seen.this_pc,
                new: !first_look && !seen.this_pc,
                online: true,
                made_up_address: seen.mac.is_made_up(),
                first_seen: now,
                last_seen: now,
            });
            device.addresses.clone_from(&seen.addresses);
            device.this_pc = seen.this_pc;
            device.online = true;
            device.last_seen = now;
            // Devices don't always answer. What they said before still holds.
            device.name = seen.name.clone().or(device.name.take());
            device.model = seen.model.clone().or(device.model.take());
            device.maker = seen.maker.clone().or(device.maker.take());
            if seen.kind != Kind::Unknown {
                device.kind = seen.kind;
            }
            if unknown && device.new {
                new.push(device.clone());
            }
        }
        new
    }

    /// The person knows this device.
    pub fn accept(&mut self, home: &Home, mac: Mac) -> bool {
        self.change(home, mac, |device| device.new = false)
    }

    /// Gives it a name. An empty one goes back to what it calls itself.
    pub fn rename(&mut self, home: &Home, mac: Mac, name: &str) -> bool {
        self.change(home, mac, |device| device.own_name = plain(name))
    }

    /// Takes it off the list. If it comes back, it is new again.
    pub fn forget(&mut self, home: &Home, mac: Mac) -> bool {
        self.networks.get_mut(&key(home)).is_some_and(|n| n.remove(&mac).is_some())
    }

    fn change(&mut self, home: &Home, mac: Mac, change: impl FnOnce(&mut Device)) -> bool {
        self.networks.get_mut(&key(home)).and_then(|n| n.get_mut(&mac)).map(change).is_some()
    }
}

fn key(home: &Home) -> String {
    match (home.router_mac, home.router) {
        (Some(mac), _) => mac.to_string(),
        (None, Some(router)) => router.to_string(),
        (None, None) => "no router".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::tests::home;
    use time::Duration;

    fn seen(last: u8) -> Seen {
        Seen {
            mac: Mac([0xb8, 0x27, 0xeb, 0, 0, last]),
            addresses: vec![[192, 168, 1, last].into()],
            name: Some(format!("Device {last}")),
            model: None,
            maker: None,
            kind: Kind::Tv,
            this_pc: false,
        }
    }

    #[test]
    fn only_later_arrivals_are_new_until_accepted() {
        let home = home([192, 168, 1, 7], 24);
        let now = OffsetDateTime::now_utc();
        let mut known = Known::default();
        assert!(known.update(&home, &[seen(1), seen(2)], now).is_empty());

        let later = now + Duration::hours(1);
        let mut quiet = seen(1);
        (quiet.name, quiet.kind) = (None, Kind::Unknown);
        let new = known.update(&home, &[quiet, seen(3)], later);
        assert_eq!(new.iter().map(|d| d.mac).collect::<Vec<_>>(), [seen(3).mac]);
        assert!(known.update(&home, &[seen(3)], later).is_empty(), "reported once");

        let list = known.devices(&home);
        assert_eq!((list[0].mac, list[0].new), (seen(3).mac, true));
        let one = list.iter().find(|d| d.mac == seen(1).mac).unwrap();
        assert_eq!(
            (one.name.as_deref(), one.kind, one.online),
            (Some("Device 1"), Kind::Tv, false)
        );
        assert_eq!((one.first_seen, one.last_seen), (now, later));

        assert!(known.accept(&home, seen(3).mac));
        assert!(known.rename(&home, seen(3).mac, " Bedroom \n"));
        let list = known.devices(&home);
        let three = list.iter().find(|d| d.mac == seen(3).mac).unwrap();
        assert_eq!((three.new, three.own_name.as_deref()), (false, Some("Bedroom")));
        assert!(!known.accept(&home, seen(9).mac));
    }

    #[test]
    fn networks_are_kept_apart_and_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("deep/devices.json");
        let mut cafe = home([192, 168, 1, 7], 24);
        cafe.router_mac = Some(seen(200).mac);
        let home = home([192, 168, 1, 7], 24);
        let mut known = Known::load(&path).unwrap();
        known.update(&home, &[seen(1)], OffsetDateTime::now_utc());
        assert!(known.update(&cafe, &[seen(1), seen(2)], OffsetDateTime::now_utc()).is_empty());
        known.save(&path).unwrap();
        let again = Known::load(&path).unwrap();
        assert_eq!(again.devices(&home).len(), 1);
        assert_eq!(again.devices(&cafe).len(), 2);
        fs::write(&path, "{").unwrap();
        assert!(matches!(Known::load(&path), Err(KnownError::Damaged(_))));
    }
}

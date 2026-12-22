//! What a person can choose on the router screen, and how it becomes a
//! settings document.
//!
//! Passwords and keys go in and never come out: [`Wishes::of`] only says
//! whether there is one. What the screen doesn't know about, such as VPN
//! devices and port forwards, stays as it is.

use serde::{Deserialize, Serialize};

use crate::agent::Info;
use crate::bundle::{
    Bundle, Dns, DnsProvider, Network, Networks, RouterSettings, Security, Wifi, WifiName,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Wishes {
    /// The name of the router in the network. Empty to leave it alone.
    pub name: String,
    /// Two letters. Wi-Fi rules differ by country.
    pub country: String,
    /// The Wi-Fi at home. An empty name leaves it alone.
    pub home: WifiWish,
    pub guest: ZoneWish,
    pub smart: ZoneWish,
    pub dns: DnsProvider,
    pub encrypted_dns: bool,
    /// Devices that ask somebody else still get the chosen answers.
    pub force_dns: bool,
    pub safe_search: bool,
    /// Blocked names, with everything below them.
    pub block: Vec<String>,
    pub https_only: bool,
    /// Whether programs may open ports by themselves.
    pub upnp: bool,
    /// Block known criminal networks, except the addresses listed.
    pub block_bad_addresses: bool,
    pub allow_addresses: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct WifiWish {
    pub name: String,
    /// A new password. Empty keeps the one there is. Always empty on the way
    /// out.
    #[serde(default, serialize_with = "nothing")]
    pub password: String,
    /// Whether the router has a password for this already.
    #[serde(default)]
    pub has_password: bool,
}

fn nothing<S: serde::Serializer>(_: &str, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str("")
}

impl std::fmt::Debug for WifiWish {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WifiWish").field("name", &self.name).finish_non_exhaustive()
    }
}

/// A network that is kept apart from home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct ZoneWish {
    pub on: bool,
    pub wifi: WifiWish,
    /// Sockets that belong to it.
    pub ports: Vec<String>,
    pub internet: bool,
}

impl Default for ZoneWish {
    fn default() -> Self {
        Self { on: false, wifi: WifiWish::default(), ports: Vec::new(), internet: true }
    }
}

impl WifiWish {
    fn of(wifi: Option<&WifiName>) -> Self {
        wifi.map_or_else(Self::default, |w| Self {
            name: w.name.clone(),
            password: String::new(),
            has_password: !w.password.is_empty(),
        })
    }

    fn with(self, old: Option<WifiName>) -> Option<WifiName> {
        if self.name.is_empty() {
            return None;
        }
        let (kept, security) = old.map(|w| (w.password, w.security)).unwrap_or_default();
        let password = if self.password.is_empty() { kept } else { self.password };
        Some(WifiName { name: self.name, password, security })
    }
}

impl ZoneWish {
    fn of(network: Option<&Network>, wifi: Option<&WifiName>) -> Self {
        Self {
            on: network.is_some(),
            wifi: WifiWish::of(wifi),
            ports: network.map(|n| n.ports.clone()).unwrap_or_default(),
            internet: network.and_then(|n| n.internet).unwrap_or(true),
        }
    }

    fn into_network(self, old: Option<Network>, free: &mut FreeNetworks) -> Option<Network> {
        self.on.then(|| Network {
            address: old.map_or_else(|| free.next(), |n| n.address),
            ports: self.ports,
            internet: (!self.internet).then_some(false),
        })
    }
}

impl Wishes {
    /// What the router has now, or good first choices for a new one.
    pub fn of(bundle: Option<&Bundle>, info: &Info) -> Self {
        let Some(b) = bundle else {
            return Self {
                encrypted_dns: info.capabilities.encrypted_dns,
                force_dns: true,
                https_only: true,
                ..Self::default()
            };
        };
        let wifi = b.wifi.clone().unwrap_or_default();
        let nets = b.networks.clone().unwrap_or_default();
        // Without a part for it, the router still asks the provider.
        let dns = b.dns.clone().unwrap_or(Dns { provider: DnsProvider::Isp, ..Dns::default() });
        let security = b.security.clone().unwrap_or_default();
        Self {
            name: b.router.as_ref().and_then(|r| r.hostname.clone()).unwrap_or_default(),
            country: wifi.country.clone().unwrap_or_default(),
            home: WifiWish::of(wifi.main.as_ref()),
            guest: ZoneWish::of(nets.guest.as_ref(), wifi.guest.as_ref()),
            smart: ZoneWish::of(nets.smart.as_ref(), wifi.smart.as_ref()),
            dns: dns.provider,
            encrypted_dns: dns.encrypted,
            force_dns: dns.force,
            safe_search: dns.safe_search,
            block: dns.block,
            https_only: security.https_only.unwrap_or(false),
            upnp: security.upnp.unwrap_or(info.capabilities.upnp),
            block_bad_addresses: security.block_bad_addresses.unwrap_or(false),
            allow_addresses: security.allow_addresses.unwrap_or_default(),
        }
    }

    /// Puts the wishes into the settings that are on the router now.
    pub fn into_bundle(self, old: Option<Bundle>, info: &Info) -> Bundle {
        let mut b = old.unwrap_or_default();
        let nets = b.networks.take().unwrap_or_default();
        let wifi = b.wifi.take().unwrap_or_default();

        if !self.name.is_empty() {
            let old = b.router.take().unwrap_or_default();
            b.router = Some(RouterSettings { hostname: Some(self.name), ..old });
        }

        let guest_wifi = self.guest.on.then(|| self.guest.wifi.clone().with(wifi.guest)).flatten();
        let smart_wifi = self.smart.on.then(|| self.smart.wifi.clone().with(wifi.smart)).flatten();
        let mut free = FreeNetworks::new(&nets, &b, info);
        let networks = Networks {
            guest: self.guest.into_network(nets.guest, &mut free),
            smart: self.smart.into_network(nets.smart, &mut free),
            lan: nets.lan,
        };
        b.networks = (networks != Networks::default()).then_some(networks);

        if info.capabilities.wifi {
            let wifi = Wifi {
                country: (!self.country.is_empty()).then(|| self.country.to_ascii_uppercase()),
                main: self.home.with(wifi.main),
                guest: guest_wifi,
                smart: smart_wifi,
            };
            b.wifi = (wifi != Wifi::default()).then_some(wifi);
        }

        b.dns = Some(Dns {
            provider: self.dns,
            encrypted: self.encrypted_dns && self.dns != DnsProvider::Isp,
            force: self.force_dns,
            safe_search: self.safe_search,
            block: self.block.iter().filter_map(|name| domain(name)).collect(),
        });
        let security = b.security.take().unwrap_or_default();
        b.security = Some(Security {
            https_only: Some(self.https_only),
            upnp: info.capabilities.upnp.then_some(self.upnp),
            block_bad_addresses: info.blocklist.is_some().then_some(self.block_bad_addresses),
            allow_addresses: info.blocklist.is_some().then(|| {
                let lines = self.allow_addresses.iter().map(|line| line.trim());
                lines.filter(|line| !line.is_empty()).map(str::to_owned).collect()
            }),
            ..security
        });
        b
    }
}

/// `https://Example.com/page` was meant as `example.com`.
fn domain(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let text = text.split_once("://").map_or(text.as_str(), |(_, rest)| rest);
    let name = text.split(['/', ':', '?']).next().unwrap_or_default().trim_matches('.');
    (!name.is_empty()).then(|| name.to_owned())
}

/// Networks that nobody at home uses yet.
struct FreeNetworks {
    taken: Vec<String>,
}

impl FreeNetworks {
    fn new(nets: &Networks, bundle: &Bundle, info: &Info) -> Self {
        let named = [&nets.lan, &nets.guest, &nets.smart].into_iter().flatten();
        let mut taken: Vec<String> = named.map(|n| n.address.clone()).collect();
        taken.extend(info.lan.clone());
        taken.extend(bundle.vpn.as_ref().map(|v| v.address.clone()));
        // The network in front of the router, if that is a private one too.
        taken.extend(info.internet.address.clone());
        Self { taken }
    }

    fn next(&mut self) -> String {
        // The home network may be as large as a /16, so the first two numbers
        // have to differ for a sure answer. Within 192.168 the third is enough
        // for the usual /24.
        let wide = self.taken.iter().any(|t| {
            t.starts_with("192.168.")
                && t.split_once('/').and_then(|(_, b)| b.parse().ok()).is_some_and(|b: u8| b < 24)
        });
        let choices = (50..=90).step_by(10).map(|n| (format!("192.168.{n}."), !wide));
        let others = (50..=90).step_by(10).map(|n| (format!("172.{}.0.", 16 + n / 10), true));
        let prefix = choices
            .chain(others)
            .filter(|(_, fits)| *fits)
            .map(|(prefix, _)| prefix)
            .find(|p| !self.taken.iter().any(|t| t.starts_with(p.as_str())))
            // Checked again with everything else before it reaches the router.
            .unwrap_or_else(|| "192.168.50.".to_owned());
        let address = format!("{prefix}1/24");
        self.taken.push(address.clone());
        address
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn info(lan: &str) -> Info {
        serde_json::from_value(json!({
            "api": 1,
            "board": {
                "name": "x", "model": "x", "filesystem": "squashfs", "efi": false,
                "target": "x86/64", "version": "25.12.7", "revision": "r1"
            },
            "capabilities": { "wifi": true, "wireguard": true, "encrypted_dns": true },
            "ports": ["lan1", "lan2"],
            "lan": lan,
            "internet": { "up": true, "address": "192.168.50.23" }
        }))
        .unwrap()
    }

    fn wifi(name: &str, password: &str) -> WifiWish {
        WifiWish { name: name.into(), password: password.into(), has_password: false }
    }

    #[test]
    fn first_wishes_become_settings_the_router_takes() {
        let info = info("192.168.1.1/24");
        let mut wishes = Wishes::of(None, &info);
        assert_eq!(wishes.dns, DnsProvider::Quad9);
        wishes.country = "de".into();
        wishes.home = wifi("Home", "a long password");
        wishes.guest =
            ZoneWish { on: true, wifi: wifi("Guests", "another password"), ..wishes.guest };
        wishes.block = vec![" https://Example.com/page ".into(), String::new()];

        let bundle = wishes.into_bundle(None, &info);
        assert_eq!(bundle.problems(&info.facts()), []);
        assert_eq!(bundle.wifi.unwrap().country.as_deref(), Some("DE"));
        assert_eq!(bundle.dns.unwrap().block, ["example.com"]);
        // 192.168.50 is in use in front of the router.
        assert_eq!(bundle.networks.unwrap().guest.unwrap().address, "192.168.60.1/24");
    }

    #[test]
    fn passwords_stay_and_never_come_out() {
        let info = info("192.168.1.1/24");
        let mut first = Wishes::of(None, &info);
        first.home = wifi("Home", "a long password");
        let bundle = first.into_bundle(None, &info);

        let seen = serde_json::to_value(Wishes::of(Some(&bundle), &info)).unwrap();
        assert!(!seen.to_string().contains("a long password"));
        assert_eq!(seen["home"], json!({ "name": "Home", "password": "", "has_password": true }));

        let back: Wishes = serde_json::from_value(seen).unwrap();
        assert_eq!(back.into_bundle(Some(bundle.clone()), &info), bundle);
    }

    #[test]
    fn what_the_screen_does_not_know_stays() {
        let info = info("192.168.1.1/24");
        let old: Bundle = serde_json::from_value(json!({
            "format": "hueter-router-bundle", "version": 1,
            "router": { "timezone": "Europe/Berlin" },
            "networks": { "guest": { "address": "10.7.0.1/24" } },
            "vpn": { "address": "10.90.0.1/24", "port": 51820, "peers": [] },
            "security": { "ssh": "off" }
        }))
        .unwrap();
        let mut wishes = Wishes::of(Some(&old), &info);
        assert_eq!(wishes.dns, DnsProvider::Isp);
        wishes.smart.on = true;
        let new = wishes.into_bundle(Some(old.clone()), &info);
        assert_eq!((&new.router, &new.vpn), (&old.router, &old.vpn));
        assert_eq!(new.security.as_ref().unwrap().ssh, old.security.unwrap().ssh);
        let nets = new.networks.unwrap();
        assert_eq!(nets.guest, old.networks.unwrap().guest);
        assert!(nets.smart.is_some());
    }

    #[test]
    fn a_large_home_network_gets_neighbours_elsewhere() {
        let info = info("192.168.0.1/16");
        let mut wishes = Wishes::of(None, &info);
        (wishes.guest.on, wishes.smart.on) = (true, true);
        let bundle = wishes.into_bundle(None, &info);
        assert_eq!(bundle.problems(&info.facts()), []);
        let nets = bundle.networks.unwrap();
        assert_ne!(nets.guest.unwrap().address, nets.smart.unwrap().address);
    }
}

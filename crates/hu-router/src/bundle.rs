//! The router config bundle: everything Hüter sets on a router, as one small
//! document. The format is described in `docs/formats/router-bundle.md`.
//!
//! The router's agent checks a bundle again before it uses it. The checks here
//! exist so the app can point at the field that is wrong while the person is
//! still typing.

use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "hueter-router-bundle";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub format: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub router: Option<RouterSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi: Option<Wifi>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub networks: Option<Networks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<Dns>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firewall: Option<Firewall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vpn: Option<Vpn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<Security>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<Family>,
}

impl Default for Bundle {
    fn default() -> Self {
        Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            router: None,
            wifi: None,
            networks: None,
            dns: None,
            firewall: None,
            vpn: None,
            security: None,
            family: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouterSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    /// An IANA name such as `Australia/Sydney`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wifi {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<WifiName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<WifiName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<WifiName>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WifiName {
    pub name: String,
    pub password: String,
    #[serde(default)]
    pub security: WifiSecurity,
}

impl std::fmt::Debug for WifiName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WifiName")
            .field("name", &self.name)
            .field("security", &self.security)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WifiSecurity {
    /// For smart devices that can't do anything newer.
    Wpa2,
    #[default]
    #[serde(rename = "wpa2-wpa3")]
    Wpa2Wpa3,
    Wpa3,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Networks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lan: Option<Network>,
    /// Visitors: internet only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<Network>,
    /// Smart devices: internet only, but the home can reach them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Network>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    /// The router's own address with the size, such as `192.168.3.1/24`.
    pub address: String,
    /// Sockets on the router that belong to this network.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<String>,
    /// `false` keeps smart devices off the internet too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internet: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dns {
    #[serde(default)]
    pub provider: DnsProvider,
    /// Needs the `https-dns-proxy` package on the router.
    #[serde(default)]
    pub encrypted: bool,
    /// Devices with their own DNS server are sent to the router's anyway.
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub safe_search: bool,
    /// Extra names to block, with everything below them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub enum DnsProvider {
    /// Whatever the internet provider hands out. No filtering.
    Isp,
    #[default]
    Quad9,
    CloudflareSecurity,
    CloudflareFamily,
    Adguard,
    AdguardFamily,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Firewall {
    #[serde(default)]
    pub forwards: Vec<Forward>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forward {
    pub name: String,
    pub proto: Proto,
    pub port: u16,
    pub to: Ipv4Addr,
    pub to_port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Proto {
    Tcp,
    Udp,
    TcpUdp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vpn {
    pub address: String,
    pub port: u16,
    #[serde(default)]
    pub peers: Vec<Peer>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub name: String,
    pub public_key: String,
    pub preshared_key: String,
    pub address: Ipv4Addr,
}

impl std::fmt::Debug for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Peer")
            .field("name", &self.name)
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

/// Kinds of sites that some people at home can't open, on their own devices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

/// One person, the kinds of sites that are blocked for them, and their devices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "FamilyProfile"))]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub blocked: Vec<Category>,
    /// The network addresses of their devices, such as `02:00:00:00:00:01`.
    #[serde(default)]
    pub devices: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "SiteCategory"))]
pub enum Category {
    Adult,
    Gambling,
    Social,
}

pub const MOST_PROFILES: usize = 4;
const MOST_DEVICES: usize = 32;

fn check_family(family: &Family, p: &mut Problems) {
    p.unless(family.profiles.len() <= MOST_PROFILES, "family.profiles", "type");
    let mut taken = HashSet::new();
    for (i, profile) in family.profiles.iter().take(MOST_PROFILES).enumerate() {
        let at = |field: &str| format!("family.profiles.{i}.{field}");
        p.unless(clean_text(&profile.name, 30), at("name"), "text");
        let kinds = &profile.blocked;
        let twice = kinds.iter().enumerate().any(|(n, k)| kinds[..n].contains(k));
        p.unless(!twice, at("blocked"), "type");
        p.unless(profile.devices.len() <= MOST_DEVICES, at("devices"), "type");
        for mac in profile.devices.iter().take(MOST_DEVICES) {
            p.unless(is_mac(mac), at("devices"), "mac");
            p.unless(taken.insert(mac), at("devices"), "family-twice");
        }
    }
}

fn is_mac(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|x| x.len() == 2 && x.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Security {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub https_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh: Option<Ssh>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upnp: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_open_doors: Option<bool>,
    /// Block known criminal networks (Spamhaus DROP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_bad_addresses: Option<bool>,
    /// Addresses and networks that are never blocked by the above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_addresses: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ssh {
    Off,
    KeysOnly,
    Password,
}

/// Something in a bundle that can't be used. `code` picks the words from
/// `docs/copy/en/router.toml`, as `router.bundle.<code>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Problem {
    pub at: String,
    pub code: String,
}

/// What the checks need to know about the router. The agent reports it.
#[derive(Debug, Clone, Default)]
pub struct RouterFacts {
    pub lan: String,
    pub ports: Vec<String>,
    pub has_wifi: bool,
    pub wireguard: bool,
    pub encrypted_dns: bool,
}

/// Ports that would show the router, or something that must never face the
/// internet, to everybody.
const NEVER_FORWARD: [u16; 9] = [22, 23, 53, 80, 139, 443, 445, 3389, 5900];
const NEVER_FORWARD_TO: [u16; 4] = [23, 139, 445, 3389];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cidr {
    address: u32,
    first: u32,
    last: u32,
}

impl Cidr {
    /// A network a home can use: private, not tiny, and with the router on an
    /// address that devices can talk to.
    fn home(text: &str) -> Option<Self> {
        let (ip, bits) = text.split_once('/')?;
        let ip: Ipv4Addr = ip.parse().ok()?;
        let bits: u32 = bits.parse().ok()?;
        if !(16..=28).contains(&bits) || !ip.is_private() {
            return None;
        }
        let address = u32::from(ip);
        let first = address & (u32::MAX << (32 - bits));
        let last = first | (u32::MAX >> bits);
        let inside = address != first && address != last && Ipv4Addr::from(last).is_private();
        inside.then_some(Self { address, first, last })
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.first <= other.last && other.first <= self.last
    }

    fn holds(&self, ip: Ipv4Addr) -> bool {
        let ip = u32::from(ip);
        ip > self.first && ip < self.last
    }
}

struct Problems(Vec<Problem>);

impl Problems {
    fn add(&mut self, at: impl Into<String>, code: &str) {
        self.0.push(Problem { at: at.into(), code: code.to_owned() });
    }

    fn unless(&mut self, ok: bool, at: impl Into<String>, code: &str) {
        if !ok {
            self.add(at, code);
        }
    }
}

fn clean_text(text: &str, max: usize) -> bool {
    !text.is_empty() && text.len() <= max && !text.chars().any(char::is_control)
}

fn is_domain(name: &str) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    name.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(label_ok)
        && labels
            .last()
            .is_some_and(|tld| tld.len() >= 2 && tld.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// An address or network the person may name as an exception to blocking.
fn is_exception(text: &str) -> bool {
    let (address, prefix) = match text.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (text, None),
    };
    let Ok(address) = address.parse::<IpAddr>() else {
        return false;
    };
    let (widest, bits) = if address.is_ipv4() { (8, 32) } else { (16, 128) };
    prefix.is_none_or(|p| {
        p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u8>().is_ok_and(|p| (widest..=bits).contains(&p))
    })
}

impl Bundle {
    /// Everything that is wrong with this bundle for this router. Empty means
    /// the router will take it.
    pub fn problems(&self, facts: &RouterFacts) -> Vec<Problem> {
        let mut p = Problems(Vec::new());
        p.unless(self.format == FORMAT, "format", "format");
        p.unless(self.version == VERSION, "version", "version");
        if !p.0.is_empty() {
            return p.0;
        }

        if let Some(name) = self.router.as_ref().and_then(|r| r.hostname.as_deref()) {
            let ok = !name.is_empty()
                && name.len() <= 63
                && !name.starts_with('-')
                && !name.ends_with('-')
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            p.unless(ok, "router.hostname", "hostname");
        }

        let nets = self.networks.clone().unwrap_or_default();
        let lan = nets.lan.as_ref().map_or(facts.lan.as_str(), |n| n.address.as_str());

        if let Some(wifi) = &self.wifi {
            self.check_wifi(wifi, &nets, facts, &mut p);
        }
        if self.networks.is_some() {
            check_networks(&nets, lan, facts, &mut p);
        }
        if let Some(dns) = &self.dns {
            if dns.encrypted && dns.provider == DnsProvider::Isp {
                p.add("dns.encrypted", "dns-isp-encrypted");
            }
            if dns.encrypted && !facts.encrypted_dns {
                p.add("dns.encrypted", "needs-encrypted-dns");
            }
            p.unless(dns.block.len() <= 1000, "dns.block", "type");
            for name in &dns.block {
                p.unless(is_domain(name), "dns.block", "domain");
            }
        }
        if let Some(firewall) = &self.firewall {
            check_forwards(&firewall.forwards, lan, &mut p);
        }
        if let Some(vpn) = &self.vpn {
            check_vpn(vpn, &nets, lan, facts, &mut p);
        }
        if let Some(family) = &self.family {
            check_family(family, &mut p);
        }
        if let Some(list) = self.security.as_ref().and_then(|s| s.allow_addresses.as_ref()) {
            let at = "security.allow_addresses";
            if list.len() > 100 {
                p.add(at, "type");
            } else {
                list.iter().for_each(|entry| p.unless(is_exception(entry), at, "allow-address"));
            }
        }
        p.0
    }

    fn check_wifi(&self, wifi: &Wifi, nets: &Networks, facts: &RouterFacts, p: &mut Problems) {
        p.unless(facts.has_wifi, "wifi", "no-radio");
        if let Some(c) = &wifi.country {
            let ok = c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase());
            p.unless(ok, "wifi.country", "country");
        }
        let mut names = HashSet::new();
        let zones = [("main", &wifi.main), ("guest", &wifi.guest), ("smart", &wifi.smart)];
        for (zone, w) in zones.iter().filter_map(|(z, w)| w.as_ref().map(|w| (z, w))) {
            let at = |field| format!("wifi.{zone}.{field}");
            p.unless(clean_text(&w.name, 32), at("name"), "wifi-name");
            p.unless(names.insert(&w.name), at("name"), "wifi-name-twice");
            let ok = (12..=63).contains(&w.password.len())
                && w.password.bytes().all(|b| (b' '..=b'~').contains(&b));
            p.unless(ok, at("password"), "wifi-password");
        }
        p.unless(
            wifi.guest.is_none() || nets.guest.is_some(),
            "wifi.guest",
            "wifi-without-network",
        );
        p.unless(
            wifi.smart.is_none() || nets.smart.is_some(),
            "wifi.smart",
            "wifi-without-network",
        );
    }
}

fn check_networks(nets: &Networks, lan: &str, facts: &RouterFacts, p: &mut Problems) {
    let zones = [("guest", &nets.guest), ("smart", &nets.smart)];
    let mut seen: Vec<Cidr> = Vec::new();
    let mut taken = HashSet::new();

    match Cidr::home(lan) {
        Some(c) => seen.push(c),
        None => p.add("networks.lan.address", "address"),
    }
    if nets.lan.as_ref().is_some_and(|n| !n.ports.is_empty()) {
        p.add("networks.lan.ports", "type");
    }
    for (zone, net) in zones.iter().filter_map(|(z, n)| n.as_ref().map(|n| (z, n))) {
        match Cidr::home(&net.address) {
            Some(c) => {
                let free = !seen.iter().any(|other| c.overlaps(other));
                p.unless(free, format!("networks.{zone}.address"), "overlap");
                seen.push(c);
            }
            None => p.add(format!("networks.{zone}.address"), "address"),
        }
        for port in &net.ports {
            let at = format!("networks.{zone}.ports");
            p.unless(facts.ports.contains(port), at.clone(), "port-missing");
            p.unless(taken.insert(port), at, "port-twice");
        }
    }
    if !taken.is_empty() && taken.len() >= facts.ports.len() && !facts.has_wifi {
        p.add("networks", "no-home-port");
    }
}

fn check_forwards(forwards: &[Forward], lan: &str, p: &mut Problems) {
    let home = Cidr::home(lan);
    let mut taken = HashSet::new();
    for (i, f) in forwards.iter().enumerate() {
        let at = |field: &str| format!("firewall.forwards.{i}.{field}");
        p.unless(clean_text(&f.name, 40), at("name"), "text");
        p.unless(f.port != 0, at("port"), "port");
        p.unless(f.to_port != 0, at("to_port"), "port");
        if NEVER_FORWARD.contains(&f.port) || NEVER_FORWARD_TO.contains(&f.to_port) {
            p.add(at("port"), "port-dangerous");
        }
        let protos: &[Proto] = match f.proto {
            Proto::Tcp => &[Proto::Tcp],
            Proto::Udp => &[Proto::Udp],
            Proto::TcpUdp => &[Proto::Tcp, Proto::Udp],
        };
        for proto in protos {
            p.unless(taken.insert((*proto as u8, f.port)), at("port"), "port-twice");
        }
        match home {
            Some(h) if h.address == u32::from(f.to) => p.add(at("to"), "forward-router"),
            Some(h) if h.holds(f.to) => {}
            _ => p.add(at("to"), "forward-target"),
        }
    }
}

fn check_vpn(vpn: &Vpn, nets: &Networks, lan: &str, facts: &RouterFacts, p: &mut Problems) {
    let Some(net) = Cidr::home(&vpn.address) else {
        p.add("vpn.address", "address");
        return;
    };
    let others = [
        Some(lan),
        nets.guest.as_ref().map(|n| &*n.address),
        nets.smart.as_ref().map(|n| &*n.address),
    ];
    for other in others.into_iter().flatten().filter_map(Cidr::home) {
        p.unless(!net.overlaps(&other), "vpn.address", "overlap");
    }
    p.unless(vpn.port >= 1024, "vpn.port", "port");
    p.unless(facts.wireguard, "vpn", "needs-wireguard");

    let mut addresses: BTreeMap<u32, ()> = BTreeMap::from([(net.address, ())]);
    let mut keys = HashSet::new();
    for (i, peer) in vpn.peers.iter().enumerate() {
        let at = |field: &str| format!("vpn.peers.{i}.{field}");
        p.unless(clean_text(&peer.name, 40), at("name"), "text");
        let key_ok = crate::vpn::is_key(&peer.public_key) && keys.insert(&peer.public_key);
        p.unless(key_ok, at("public_key"), "vpn-key");
        p.unless(crate::vpn::is_key(&peer.preshared_key), at("preshared_key"), "vpn-key");
        let free =
            net.holds(peer.address) && addresses.insert(u32::from(peer.address), ()).is_none();
        p.unless(free, at("address"), "vpn-address");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same file that `router/bundle2uci/tests/run.uc` checks on the
    /// router's side.
    const SHARED: &str = include_str!("../../../router/bundle2uci/tests/invalid.json");

    #[derive(Deserialize)]
    struct Shared {
        facts: serde_json::Value,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        bundle: serde_json::Value,
        #[serde(default)]
        facts: serde_json::Value,
        /// Things only the router knows, such as its list of time zones, or
        /// that the PC reads in a harmless way and never sends.
        #[serde(default)]
        router_only: bool,
        expect: Vec<Problem>,
    }

    #[test]
    fn agrees_with_the_check_on_the_router() {
        let shared: Shared = serde_json::from_str(SHARED).unwrap();
        for case in shared.cases {
            let fact = |name: &str| match case.facts.get(name) {
                Some(value) => value.clone(),
                None => shared.facts[name].clone(),
            };
            let facts = RouterFacts {
                lan: serde_json::from_value(fact("lan")).unwrap(),
                ports: serde_json::from_value(fact("ports")).unwrap(),
                has_wifi: !fact("radios").as_array().unwrap().is_empty(),
                wireguard: fact("wireguard").as_bool().unwrap(),
                encrypted_dns: fact("encrypted_dns").as_bool().unwrap(),
            };
            let mut json = serde_json::json!({ "format": FORMAT, "version": VERSION });
            let own = case.bundle.as_object().unwrap().clone();
            json.as_object_mut().unwrap().extend(own);

            let found = match serde_json::from_value::<Bundle>(json) {
                Ok(bundle) => bundle.problems(&facts),
                // The types already make these impossible on the PC.
                Err(_) => {
                    assert_eq!(case.expect.len(), 1, "{} can't be read", case.name);
                    let code = case.expect[0].code.as_str();
                    let impossible = [
                        "type",
                        "unknown",
                        "address",
                        "dns-provider",
                        "wifi-security",
                        "proto",
                        "ssh",
                    ];
                    assert!(impossible.contains(&code), "{} can't be read", case.name);
                    continue;
                }
            };
            let expected = if case.router_only { Vec::new() } else { case.expect };
            assert_eq!(found, expected, "{}", case.name);
        }
    }

    #[test]
    fn secrets_stay_out_of_debug_output() {
        let wifi = WifiName {
            name: "Home".into(),
            password: "very secret words".into(),
            security: WifiSecurity::default(),
        };
        assert!(!format!("{wifi:?}").contains("very secret"));
    }
}

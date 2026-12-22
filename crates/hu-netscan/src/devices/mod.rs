//! Which devices are on the home network.
//!
//! Every device that uses the network has to answer when somebody asks who has
//! its address (ARP), even if it ignores everything else. So this sends one
//! empty packet to each address and then reads who Windows found there. mDNS,
//! UPnP and the router's own list give the names.

mod known;
mod mdns;
mod ssdp;

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use known::{Device, Known, KnownError};

use crate::{Home, LookError, Mac, dns, maker, os, plain};

/// A guess at what a device is, from what it says about itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Kind {
    Router,
    Computer,
    Phone,
    Tv,
    Speaker,
    Printer,
    Camera,
    Console,
    Storage,
    SmartHome,
    #[default]
    Unknown,
}

/// One device as seen in one look around.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub mac: Mac,
    pub addresses: Vec<Ipv4Addr>,
    pub name: Option<String>,
    pub model: Option<String>,
    pub maker: Option<String>,
    pub kind: Kind,
    pub this_pc: bool,
}

/// What a device says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Hints {
    /// Best first.
    names: Vec<String>,
    model: Option<String>,
    maker: Option<String>,
    /// mDNS services such as `_ipp._tcp`, and UPnP device types.
    services: Vec<String>,
}

type AllHints = BTreeMap<Ipv4Addr, Hints>;

/// Looks around for about four seconds.
pub fn look(home: &Home) -> Result<Vec<Seen>, LookError> {
    let wait = Duration::from_secs(2);
    let (by_mdns, by_ssdp, neighbours) = thread::scope(|scope| {
        let mdns = scope.spawn(|| mdns::ask(home, wait));
        let ssdp = scope.spawn(|| ssdp::ask(home, wait));
        let neighbours = sweep(home);
        // Names are nice to have. Without them the list is still right.
        (
            mdns.join().ok().and_then(Result::ok).unwrap_or_default(),
            ssdp.join().ok().and_then(Result::ok).unwrap_or_default(),
            neighbours,
        )
    });
    let neighbours = neighbours?;
    let mut hints = by_ssdp;
    for (ip, more) in by_mdns {
        let known = hints.entry(ip).or_default();
        known.names.extend(more.names);
        known.services.extend(more.services);
        known.model = more.model.or(known.model.take());
    }
    for (ip, name) in names_from_router(home, neighbours.iter().map(|(ip, _)| *ip)) {
        hints.entry(ip).or_default().names.push(name);
    }
    Ok(put_together(home, &neighbours, &hints))
}

/// Makes Windows ask who has each address, twice for those that sleep, and
/// reads the answers.
fn sweep(home: &Home) -> Result<Vec<(Ipv4Addr, Mac)>, LookError> {
    let socket = UdpSocket::bind((home.address, 0))?;
    let mut missing: Vec<Ipv4Addr> = home.others().collect();
    let mut found = Vec::new();
    for _ in 0..2 {
        for some in missing.chunks(64) {
            for ip in some {
                // Port 9 is "discard". Only the question for the address
                // matters, and it is asked even if this packet gets lost.
                let _ = socket.send_to(&[], (*ip, 9));
            }
            thread::sleep(Duration::from_millis(40));
        }
        thread::sleep(Duration::from_millis(1100));
        found = os::neighbours(home.card)?;
        found.retain(|(ip, mac)| home.contains(*ip) && mac.is_device() && *ip != home.address);
        missing.retain(|ip| !found.iter().any(|(other, _)| other == ip));
    }
    Ok(found)
}

/// The router usually knows the names that devices gave when they joined. Only
/// it is asked, so no name leaves the home.
fn names_from_router(home: &Home, ips: impl Iterator<Item = Ipv4Addr>) -> Vec<(Ipv4Addr, String)> {
    let Some(router) = home.router.filter(|ip| ip.is_private()) else { return Vec::new() };
    let ips: Vec<_> = ips.collect();
    let ask = |ip: Ipv4Addr| {
        let name = dns::name_of(router.into(), ip.into(), Duration::from_millis(700)).ok()??;
        Some((ip, name.split('.').next().and_then(plain)?))
    };
    thread::scope(|scope| {
        let mut names = Vec::new();
        for some in ips.chunks(32) {
            let asked: Vec<_> = some.iter().map(|&ip| scope.spawn(move || ask(ip))).collect();
            let before = names.len();
            names.extend(asked.into_iter().filter_map(|a| a.join().ok().flatten()));
            if names.len() == before && some.len() == 32 {
                break; // This router doesn't tell.
            }
        }
        names
    })
}

fn put_together(home: &Home, neighbours: &[(Ipv4Addr, Mac)], hints: &AllHints) -> Vec<Seen> {
    let mut devices: BTreeMap<Mac, Vec<Ipv4Addr>> = BTreeMap::new();
    for (ip, mac) in neighbours {
        devices.entry(*mac).or_default().push(*ip);
    }
    if let Some(mac) = home.mac {
        devices.insert(mac, vec![home.address]);
    }
    let mut seen: Vec<Seen> = devices
        .into_iter()
        .map(|(mac, mut addresses)| {
            addresses.sort_unstable();
            addresses.dedup();
            let told: Vec<&Hints> = addresses.iter().filter_map(|ip| hints.get(ip)).collect();
            let name = told.iter().flat_map(|h| &h.names).next().cloned();
            let model = told.iter().find_map(|h| h.model.clone());
            let maker = maker::maker(mac)
                .map(str::to_owned)
                .or_else(|| told.iter().find_map(|h| h.maker.clone()));
            let this_pc = home.mac == Some(mac);
            let kind = if this_pc {
                Kind::Computer
            } else if home.router.is_some_and(|router| addresses.contains(&router)) {
                Kind::Router
            } else {
                let services = told.iter().flat_map(|h| &h.services);
                guess(services, [&name, &model, &maker].into_iter().flatten())
            };
            Seen { mac, addresses, name, model, maker, kind, this_pc }
        })
        .collect();
    seen.sort_by_key(|device| {
        (device.kind != Kind::Router, !device.this_pc, device.addresses.first().copied())
    });
    seen
}

/// What it offers says more than what it is called, so services come first.
fn guess<'a>(
    services: impl Iterator<Item = &'a String>,
    words: impl Iterator<Item = &'a String>,
) -> Kind {
    const BY_SERVICE: &[(&str, Kind)] = &[
        ("_ipp", Kind::Printer),
        ("_printer", Kind::Printer),
        ("_pdl-datastream", Kind::Printer),
        ("device:printer", Kind::Printer),
        ("_axis-video", Kind::Camera),
        ("_rtsp", Kind::Camera),
        ("_androidtv", Kind::Tv),
        ("mediarenderer", Kind::Tv),
        ("_googlecast", Kind::Tv),
        ("_airplay", Kind::Tv),
        ("dial-multiscreen", Kind::Tv),
        ("zoneplayer", Kind::Speaker),
        ("_sonos", Kind::Speaker),
        ("_spotify-connect", Kind::Speaker),
        ("_raop", Kind::Speaker),
        ("_hap", Kind::SmartHome),
        ("_matter", Kind::SmartHome),
        ("_hue", Kind::SmartHome),
        ("_esphomelib", Kind::SmartHome),
        ("_shelly", Kind::SmartHome),
        ("_adisk", Kind::Storage),
        ("_nfs", Kind::Storage),
        ("_apple-mobdev2", Kind::Phone),
        ("_smb", Kind::Computer),
        ("_workstation", Kind::Computer),
        ("_rdp", Kind::Computer),
        ("_ssh", Kind::Computer),
    ];
    // Whole words, so that "tv" isn't found in "Nestvideo".
    const BY_WORD: &[(&str, Kind)] = &[
        ("iphone", Kind::Phone),
        ("ipad", Kind::Phone),
        ("android", Kind::Phone),
        ("galaxy", Kind::Phone),
        ("pixel", Kind::Phone),
        ("playstation", Kind::Console),
        ("xbox", Kind::Console),
        ("nintendo", Kind::Console),
        ("tv", Kind::Tv),
        ("bravia", Kind::Tv),
        ("roku", Kind::Tv),
        ("chromecast", Kind::Tv),
        ("sonos", Kind::Speaker),
        ("homepod", Kind::Speaker),
        ("echo", Kind::Speaker),
        ("printer", Kind::Printer),
        ("laserjet", Kind::Printer),
        ("officejet", Kind::Printer),
        ("brother", Kind::Printer),
        ("epson", Kind::Printer),
        ("camera", Kind::Camera),
        ("hikvision", Kind::Camera),
        ("dahua", Kind::Camera),
        ("reolink", Kind::Camera),
        ("synology", Kind::Storage),
        ("qnap", Kind::Storage),
        ("nas", Kind::Storage),
        ("macbook", Kind::Computer),
        ("imac", Kind::Computer),
        ("laptop", Kind::Computer),
        ("desktop", Kind::Computer),
        ("pc", Kind::Computer),
        ("espressif", Kind::SmartHome),
        ("tuya", Kind::SmartHome),
        ("shelly", Kind::SmartHome),
        ("tasmota", Kind::SmartHome),
        ("philips", Kind::SmartHome),
    ];
    let services: Vec<String> = services.map(|s| s.to_ascii_lowercase()).collect();
    let words: Vec<String> = words
        .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()))
        .map(str::to_ascii_lowercase)
        .collect();
    let by_service = BY_SERVICE.iter().find(|(s, _)| services.iter().any(|have| have.contains(s)));
    let by_word = BY_WORD.iter().find(|(w, _)| words.iter().any(|have| have == w));
    // A printer called "Brother" offers files too, and a speaker plays media.
    by_word.or(by_service).map(|(_, kind)| *kind).unwrap_or_default()
}

/// Sends a question to a group on the home network and hands over each answer
/// that comes from the home network.
fn ask_group(
    home: &Home,
    to: (Ipv4Addr, u16),
    questions: &[Vec<u8>],
    wait: Duration,
    mut answer: impl FnMut(Ipv4Addr, &[u8]),
) -> std::io::Result<()> {
    let socket = UdpSocket::bind((home.address, 0))?;
    // Never further than the home network.
    socket.set_multicast_ttl_v4(1)?;
    let end = std::time::Instant::now() + wait;
    let again = std::time::Instant::now() + wait / 3;
    let mut rounds = 0;
    let mut buffer = [0; 9000];
    loop {
        let now = std::time::Instant::now();
        // Wi-Fi drops packets to groups more often than others. Ask twice.
        if rounds == 0 || (rounds == 1 && now >= again) {
            rounds += 1;
            for question in questions {
                socket.send_to(question, to)?;
            }
        }
        let until = if rounds == 1 { again } else { end };
        let left = until.saturating_duration_since(now).max(Duration::from_millis(1));
        if now >= end {
            return Ok(());
        }
        socket.set_read_timeout(Some(left))?;
        // An error here is a timeout, or one device saying "not me".
        if let Ok((size, from)) = socket.recv_from(&mut buffer)
            && let IpAddr::V4(from) = from.ip()
            && home.contains(from)
        {
            answer(from, &buffer[..size]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::tests::home;

    fn mac(last: u8) -> Mac {
        Mac([0xb8, 0x27, 0xeb, 0, 0, last])
    }

    #[test]
    fn one_device_with_two_addresses_is_listed_once_and_the_router_first() {
        let mut home = home([192, 168, 1, 7], 24);
        home.mac = Some(mac(7));
        home.router = Some([192, 168, 1, 1].into());
        let at = |last: u8| Ipv4Addr::from([192, 168, 1, last]);
        let hints = AllHints::from([(
            at(9),
            Hints {
                names: vec!["Office".to_owned()],
                services: vec!["_ipp._tcp".to_owned()],
                ..Hints::default()
            },
        )]);
        let seen = put_together(
            &home,
            &[(at(9), mac(9)), (at(3), mac(9)), (at(1), mac(1)), (at(1), mac(1))],
            &hints,
        );
        let list: Vec<_> = seen.iter().map(|d| (d.mac, d.addresses.clone(), d.kind)).collect();
        assert_eq!(
            list,
            [
                (mac(1), vec![at(1)], Kind::Router),
                (mac(7), vec![at(7)], Kind::Computer),
                (mac(9), vec![at(3), at(9)], Kind::Printer),
            ]
        );
        assert!(seen[1].this_pc);
        assert_eq!(seen[2].name.as_deref(), Some("Office"));
        assert!(seen[2].maker.as_deref().unwrap().starts_with("Raspberry Pi"));
    }

    #[test]
    fn guesses_kinds_from_whole_words_and_services() {
        let guess = |services: &[&str], words: &[&str]| {
            let own = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            super::guess(own(services).iter(), own(words).iter())
        };
        assert_eq!(guess(&[], &["Sams-iPhone"]), Kind::Phone);
        assert_eq!(guess(&["_googlecast._tcp"], &["Living room TV"]), Kind::Tv);
        assert_eq!(guess(&["_smb._tcp"], &["Synology"]), Kind::Storage);
        assert_eq!(guess(&["_hap._tcp"], &[]), Kind::SmartHome);
        assert_eq!(guess(&[], &["Nestvideo"]), Kind::Unknown);
    }
}

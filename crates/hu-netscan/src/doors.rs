//! Open doors: programs on this PC, and devices at home, that let others
//! connect to them.
//!
//! Devices are only asked whether a door opens. Nothing signs in, sends a
//! password or reads what is behind it.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, TcpStream};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::devices::Device;
use crate::{LookError, Mac, connections, os};

/// What a door is usually for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Use {
    FileTransfer,
    SecureShell,
    Telnet,
    WebPage,
    WindowsServices,
    FileSharing,
    Camera,
    RemoteDesktop,
    ScreenSharing,
    AndroidDebugging,
    RemoteManagement,
    Printing,
    Other,
}

/// Port, use, and whether it is worth closing: these have no encryption, and
/// often no password.
const KNOWN: &[(u16, Use, bool)] = &[
    (21, Use::FileTransfer, true),
    (22, Use::SecureShell, false),
    (23, Use::Telnet, true),
    (80, Use::WebPage, false),
    (135, Use::WindowsServices, false),
    (139, Use::FileSharing, false),
    (443, Use::WebPage, false),
    (445, Use::FileSharing, false),
    (554, Use::Camera, false),
    (2323, Use::Telnet, true),
    (3389, Use::RemoteDesktop, false),
    (5555, Use::AndroidDebugging, true),
    (5900, Use::ScreenSharing, true),
    (5985, Use::RemoteManagement, false),
    (5986, Use::RemoteManagement, false),
    (8080, Use::WebPage, false),
    (8443, Use::WebPage, false),
    (9100, Use::Printing, false),
];

fn known(port: u16) -> (Use, bool) {
    KNOWN
        .iter()
        .find(|(p, ..)| *p == port)
        .map_or((Use::Other, false), |&(_, used_for, risky)| (used_for, risky))
}

/// A program on this PC that waits for connections from other devices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct PcDoor {
    pub port: u16,
    pub used_for: Use,
    pub risky: bool,
    pub app: String,
    pub path: Option<String>,
}

/// A folder that this PC shares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Share {
    pub name: String,
}

/// A door on another device at home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct DeviceDoor {
    pub mac: Mac,
    pub address: Ipv4Addr,
    pub port: u16,
    pub used_for: Use,
    pub risky: bool,
}

/// Programs on this PC that others could connect to, if the firewall lets them.
pub fn on_this_pc() -> Result<Vec<PcDoor>, LookError> {
    let mut doors = BTreeMap::new();
    for socket in os::sockets()? {
        if socket.remote.is_some() || socket.local.ip().is_loopback() {
            continue;
        }
        let port = socket.local.port();
        doors.entry((port, socket.process)).or_insert_with(|| {
            let (used_for, risky) = known(port);
            let (app, path) = connections::describe(socket.process);
            PcDoor { port, used_for, risky, app, path }
        });
    }
    let mut doors: Vec<_> = doors.into_values().collect();
    doors.sort_by_key(|door| (!door.risky, door.used_for == Use::Other, door.port));
    Ok(doors)
}

pub fn shares() -> Result<Vec<Share>, LookError> {
    os::shares()
}

/// Knocks on the well-known doors of the devices that are online.
pub fn on_devices(devices: &[Device]) -> Vec<DeviceDoor> {
    let wait = Duration::from_millis(800);
    let ports: Vec<u16> = KNOWN.iter().map(|(port, ..)| *port).collect();
    knock(devices, &ports, wait)
}

fn knock(devices: &[Device], ports: &[u16], wait: Duration) -> Vec<DeviceDoor> {
    let targets: Vec<_> = devices
        .iter()
        .filter(|d| d.online && !d.this_pc)
        .filter_map(|d| Some((d.mac, *d.addresses.first()?)))
        .filter(|(_, address)| address.is_private() || address.is_loopback())
        .collect();
    let mut doors = Vec::new();
    // A few devices at a time, and one door after the other on each: small
    // devices don't take many connections at once.
    for some in targets.chunks(32) {
        doors.extend(thread::scope(|scope| {
            let knocking: Vec<_> = some
                .iter()
                .map(|&(mac, address)| {
                    scope.spawn(move || {
                        let open = |port: &&u16| {
                            TcpStream::connect_timeout(&(address, **port).into(), wait).is_ok()
                        };
                        ports
                            .iter()
                            .filter(open)
                            .map(|&port| {
                                let (used_for, risky) = known(port);
                                DeviceDoor { mac, address, port, used_for, risky }
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            knocking.into_iter().flat_map(|k| k.join().unwrap_or_default()).collect::<Vec<_>>()
        }));
    }
    doors.sort_by_key(|door| (!door.risky, door.address, door.port));
    doors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Kind;
    use std::net::TcpListener;
    use time::OffsetDateTime;

    fn device(online: bool) -> Device {
        Device {
            mac: Mac([0xb8, 0x27, 0xeb, 0, 0, 1]),
            addresses: vec![Ipv4Addr::LOCALHOST],
            name: None,
            own_name: None,
            model: None,
            maker: None,
            kind: Kind::Unknown,
            this_pc: false,
            new: false,
            online,
            made_up_address: false,
            first_seen: OffsetDateTime::UNIX_EPOCH,
            last_seen: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn finds_open_doors_and_only_those() {
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_port = open.local_addr().unwrap().port();
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let wait = Duration::from_millis(500);
        let doors = knock(&[device(true)], &[closed, open_port], wait);
        assert_eq!(doors.iter().map(|d| d.port).collect::<Vec<_>>(), [open_port]);
        assert_eq!(knock(&[device(false)], &[open_port], wait), []);
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn lists_programs_others_could_reach_and_skips_the_rest() {
        let public = TcpListener::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
        let reachable = TcpListener::bind("0.0.0.0:0").unwrap();
        let private = TcpListener::bind("127.0.0.1:0").unwrap();
        let doors = on_this_pc().unwrap();
        let has = |port: u16| doors.iter().any(|d| d.port == port);
        assert!(has(reachable.local_addr().unwrap().port()));
        assert!(!has(private.local_addr().unwrap().port()));
        assert!(!has(public), "closed again");
    }

    #[test]
    fn unencrypted_doors_are_the_risky_ones() {
        assert_eq!(known(23), (Use::Telnet, true));
        assert_eq!(known(443), (Use::WebPage, false));
        assert_eq!(known(50000), (Use::Other, false));
    }
}

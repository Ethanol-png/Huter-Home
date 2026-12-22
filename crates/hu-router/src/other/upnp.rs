//! Ports that devices at home have opened to the internet through UPnP.
//!
//! UPnP needs no password: any device or program at home can ask the router to
//! open a port. That is handy for games and risky for cameras. This lists the
//! openings, closes the ones the person picks, and can open them again.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::soap::{Device, Service, SoapError, http};
use crate::client::Address;

const KINDS: [&str; 2] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
];
/// No sane router has more openings, and a broken one could go on for ever.
const MAX_OPENINGS: u16 = 1000;

// Error codes from the UPnP standard.
const NO_SUCH_INDEX: u32 = 713;
const NO_SUCH_ENTRY: u32 = 714;
const NOT_AUTHORIZED: u32 = 606;

#[derive(Debug, thiserror::Error)]
pub enum UpnpError {
    #[error(transparent)]
    Soap(#[from] SoapError),
    #[error("the network can't be used: {0}")]
    Network(std::io::Error),
    #[error("the way back could not be saved, so nothing was changed: {0}")]
    NotSaved(std::io::Error),
    /// Many routers only let the device that opened a port close it again.
    #[error("the router only lets the device itself close this port")]
    NotAllowed,
    #[error("the router said yes, but the port is still open")]
    StillOpen,
}

impl From<u32> for UpnpError {
    fn from(code: u32) -> Self {
        Self::Soap(SoapError::Refused { code })
    }
}

/// One port that leads from the internet to a device at home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Opening {
    /// The port on the internet side.
    pub port: u16,
    /// `TCP` or `UDP`.
    pub protocol: String,
    /// The device it leads to.
    pub device: String,
    pub device_port: u16,
    /// What the program called itself. Anybody can write anything here.
    pub name: String,
    pub on: bool,
    /// Who may come in. Empty for the whole internet.
    #[serde(default)]
    pub from: String,
    /// How long it stays open by itself. 0 for always.
    #[serde(default)]
    pub seconds: u32,
}

/// A router that opens ports on request.
#[derive(Debug)]
pub struct Gateway {
    pub address: IpAddr,
    pub maker: String,
    pub model: String,
    device: Device,
    service: Service,
}

/// Asks the home network which routers offer UPnP. Takes `wait` long.
///
/// `router` is asked directly as well, because some Wi-Fi access points drop
/// the question to everybody.
pub fn find(router: Option<Ipv4Addr>, wait: Duration) -> Result<Vec<Gateway>, UpnpError> {
    let mut found: Vec<(String, IpAddr)> = Vec::new();
    for (location, from) in search(&KINDS, router, wait).map_err(UpnpError::Network)? {
        if !found.iter().any(|(_, ip)| *ip == from) {
            found.push((location, from));
        }
    }
    let mut gateways = Vec::new();
    for (location, from) in found {
        match Gateway::open(&location, from) {
            Ok(gateway) => gateways.push(gateway),
            // Something else that answered, or a router without this service.
            Err(UpnpError::Soap(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(gateways)
}

/// SSDP, UPnP's "is anybody there?". Returns description links and who sent
/// them.
pub(super) fn search(
    kinds: &[&str],
    router: Option<Ipv4Addr>,
    wait: Duration,
) -> std::io::Result<Vec<(String, IpAddr)>> {
    let everybody = SocketAddr::from(([239, 255, 255, 250], 1900));
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    // Never further than the home network.
    socket.set_multicast_ttl_v4(1)?;
    let targets = [Some(everybody), router.map(|ip| SocketAddr::from((ip, 1900)))];
    for kind in kinds {
        for to in targets.into_iter().flatten() {
            let question = format!(
                "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\n\
                 MX: 1\r\nST: {kind}\r\n\r\n"
            );
            // One of the two may fail, for example without a default route.
            let _ = socket.send_to(question.as_bytes(), to);
        }
    }

    let mut answers = Vec::new();
    let end = Instant::now() + wait;
    let mut buffer = [0; 2048];
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
        socket.set_read_timeout(Some(left))?;
        let Ok((size, from)) = socket.recv_from(&mut buffer) else { continue };
        let Some(location) = location(&buffer[..size]) else { continue };
        if Address::new(from.ip()).is_ok() && answers.len() < 64 {
            answers.push((location, from.ip()));
        }
    }
    Ok(answers)
}

fn location(answer: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(answer).ok()?;
    let mut lines = text.split("\r\n");
    lines.next().filter(|first| first.starts_with("HTTP/1.1 200"))?;
    lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("location").then(|| value.trim().to_owned())
    })
}

impl Gateway {
    fn open(location: &str, from: IpAddr) -> Result<Self, UpnpError> {
        let device = Device::open(http().build().map_err(SoapError::from)?, location, from)?;
        let mut candidates = device.services.iter().filter(|s| {
            s.kind.contains(":service:WANIPConnection:")
                || s.kind.contains(":service:WANPPPConnection:")
        });
        // Some routers list one of each and use only one.
        let connected = candidates.clone().find(|s| {
            device
                .call(s, "GetStatusInfo", &[], None)
                .is_ok_and(|a| a.get("NewConnectionStatus") == Some("Connected"))
        });
        let service = connected.or_else(|| candidates.next()).ok_or(SoapError::NotOffered)?.clone();
        Ok(Self {
            address: from,
            maker: device.maker.clone(),
            model: device.model.clone(),
            device,
            service,
        })
    }

    pub fn openings(&self) -> Result<Vec<Opening>, UpnpError> {
        let mut found = Vec::new();
        for index in 0..MAX_OPENINGS {
            let index = index.to_string();
            let args = [("NewPortMappingIndex", index.as_str())];
            let answer = match self.call("GetGenericPortMappingEntry", &args) {
                Ok(answer) => answer,
                // The end of the list. Routers disagree on how to say so.
                Err(SoapError::Refused { code: NO_SUCH_INDEX | NO_SUCH_ENTRY }) => break,
                Err(SoapError::Refused { .. }) if index != "0" => break,
                Err(e) => return Err(e.into()),
            };
            let (Some(port), Some(protocol), Some(device), Some(device_port)) = (
                answer.number("NewExternalPort"),
                answer.get("NewProtocol"),
                answer.get("NewInternalClient"),
                answer.number("NewInternalPort"),
            ) else {
                return Err(SoapError::Unreadable.into());
            };
            found.push(Opening {
                port,
                protocol: protocol.to_ascii_uppercase(),
                device: device.to_owned(),
                device_port,
                name: answer.get("NewPortMappingDescription").unwrap_or_default().to_owned(),
                on: answer.flag("NewEnabled").unwrap_or(true),
                from: answer.get("NewRemoteHost").unwrap_or_default().to_owned(),
                seconds: answer.number("NewLeaseDuration").unwrap_or(0),
            });
        }
        Ok(found)
    }

    /// Closes one opening. `save` stores it first, so it can be opened again.
    /// If saving fails, nothing is changed.
    pub fn close(
        &self,
        opening: &Opening,
        save: impl FnOnce(&Opening) -> std::io::Result<()>,
    ) -> Result<(), UpnpError> {
        save(opening).map_err(UpnpError::NotSaved)?;
        let port = opening.port.to_string();
        let args = [
            ("NewRemoteHost", opening.from.as_str()),
            ("NewExternalPort", port.as_str()),
            ("NewProtocol", opening.protocol.as_str()),
        ];
        match self.call("DeletePortMapping", &args) {
            Ok(_) | Err(SoapError::Refused { code: NO_SUCH_ENTRY }) => {}
            Err(SoapError::Refused { code: NOT_AUTHORIZED }) => return Err(UpnpError::NotAllowed),
            Err(e) => return Err(e.into()),
        }
        // A yes is not enough. Look again.
        let same = |o: &Opening| o.port == opening.port && o.protocol == opening.protocol;
        if self.openings()?.iter().any(same) { Err(UpnpError::StillOpen) } else { Ok(()) }
    }

    /// Opens a port again that [`Gateway::close`] closed.
    pub fn reopen(&self, opening: &Opening) -> Result<(), UpnpError> {
        let (port, device_port) = (opening.port.to_string(), opening.device_port.to_string());
        let seconds = opening.seconds.to_string();
        let args = [
            ("NewRemoteHost", opening.from.as_str()),
            ("NewExternalPort", port.as_str()),
            ("NewProtocol", opening.protocol.as_str()),
            ("NewInternalPort", device_port.as_str()),
            ("NewInternalClient", opening.device.as_str()),
            ("NewEnabled", if opening.on { "1" } else { "0" }),
            ("NewPortMappingDescription", opening.name.as_str()),
            ("NewLeaseDuration", seconds.as_str()),
        ];
        match self.call("AddPortMapping", &args) {
            Ok(_) => Ok(()),
            Err(SoapError::Refused { code: NOT_AUTHORIZED }) => Err(UpnpError::NotAllowed),
            Err(e) => Err(e.into()),
        }
    }

    fn call(&self, action: &str, args: &[(&str, &str)]) -> Result<super::soap::Answer, SoapError> {
        self.device.call(&self.service, action, args, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    const DESCRIPTION: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0"><device>
<manufacturer>Test Maker</manufacturer><modelName>T1000</modelName><deviceList><device>
<serviceList><service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
<controlURL>/ctl</controlURL></service></serviceList></device></deviceList></device></root>"#;

    /// A small router with UPnP. `strict` ones let nobody close a port.
    fn router(strict: bool) -> (String, Arc<Mutex<Vec<Opening>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/root.xml", listener.local_addr().unwrap());
        let openings = Arc::new(Mutex::new(vec![opening(8080, "Camera"), opening(3074, "Game")]));
        let state = openings.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut size, mut head) = (0, String::new());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        size = n.trim().parse().unwrap();
                    }
                    head += &line;
                }
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                let (code, text) = if head.starts_with("GET") {
                    (200, DESCRIPTION.to_owned())
                } else {
                    act(&String::from_utf8(body).unwrap(), &state, strict)
                };
                write!(
                    stream,
                    "HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                    text.len()
                )
                .unwrap();
            }
        });
        (url, openings)
    }

    fn act(body: &str, openings: &Mutex<Vec<Opening>>, strict: bool) -> (u16, String) {
        let xml = roxmltree::Document::parse(body).unwrap();
        let action = xml.root_element().first_element_child().unwrap();
        let action = action.first_element_child().unwrap();
        let arg = |name: &str| {
            action
                .children()
                .find(|n| n.tag_name().name() == name)
                .and_then(|n| n.text())
                .unwrap_or_default()
                .to_owned()
        };
        let mut list = openings.lock().unwrap();
        let fault = |code: u32| (500, format!("<f><errorCode>{code}</errorCode></f>"));
        let name = action.tag_name().name();
        let values = match name {
            "GetStatusInfo" => "<NewConnectionStatus>Connected</NewConnectionStatus>".to_owned(),
            "GetGenericPortMappingEntry" => {
                let index: usize = arg("NewPortMappingIndex").parse().unwrap();
                let Some(o) = list.get(index) else { return fault(713) };
                format!(
                    "<NewRemoteHost/><NewExternalPort>{}</NewExternalPort>\
                     <NewProtocol>{}</NewProtocol><NewInternalPort>{}</NewInternalPort>\
                     <NewInternalClient>{}</NewInternalClient><NewEnabled>1</NewEnabled>\
                     <NewPortMappingDescription>{}</NewPortMappingDescription>\
                     <NewLeaseDuration>0</NewLeaseDuration>",
                    o.port, o.protocol, o.device_port, o.device, o.name
                )
            }
            "DeletePortMapping" if strict => return fault(606),
            "DeletePortMapping" => {
                let port: u16 = arg("NewExternalPort").parse().unwrap();
                list.retain(|o| o.port != port || o.protocol != arg("NewProtocol"));
                String::new()
            }
            "AddPortMapping" => {
                let port = arg("NewExternalPort").parse().unwrap();
                list.push(opening(port, &arg("NewPortMappingDescription")));
                String::new()
            }
            _ => return fault(401),
        };
        (200, format!("<e><u:{name}Response xmlns:u=\"u\">{values}</u:{name}Response></e>"))
    }

    fn opening(port: u16, name: &str) -> Opening {
        Opening {
            port,
            protocol: "TCP".into(),
            device: "192.168.1.20".into(),
            device_port: port,
            name: name.into(),
            on: true,
            from: String::new(),
            seconds: 0,
        }
    }

    fn open(url: &str) -> Gateway {
        Gateway::open(url, "127.0.0.1".parse().unwrap()).unwrap()
    }

    #[test]
    fn lists_closes_and_reopens_a_port() {
        let (url, state) = router(false);
        let gateway = open(&url);
        assert_eq!(gateway.model, "T1000");
        let all = gateway.openings().unwrap();
        assert_eq!(all, [opening(8080, "Camera"), opening(3074, "Game")]);

        let mut saved = None;
        gateway
            .close(&all[0], |o| {
                saved = Some(o.clone());
                Ok(())
            })
            .unwrap();
        assert_eq!(gateway.openings().unwrap(), [opening(3074, "Game")]);

        gateway.reopen(&saved.unwrap()).unwrap();
        assert_eq!(state.lock().unwrap().len(), 2);
    }

    #[test]
    fn without_a_saved_way_back_nothing_is_closed() {
        let (url, state) = router(false);
        let gateway = open(&url);
        let result =
            gateway.close(&opening(8080, "Camera"), |_| Err(std::io::Error::other("full")));
        assert!(matches!(result, Err(UpnpError::NotSaved(_))));
        assert_eq!(state.lock().unwrap().len(), 2);
    }

    #[test]
    fn says_so_when_the_router_does_not_allow_it() {
        let (url, _) = router(true);
        let result = open(&url).close(&opening(8080, "Camera"), |_| Ok(()));
        assert!(matches!(result, Err(UpnpError::NotAllowed)));
    }

    #[test]
    fn only_real_answers_count() {
        let good = b"HTTP/1.1 200 OK\r\nST: x\r\nLocation: http://192.168.1.1:5000/a.xml\r\n\r\n";
        assert_eq!(location(good).as_deref(), Some("http://192.168.1.1:5000/a.xml"));
        assert_eq!(location(b"NOTIFY * HTTP/1.1\r\nLOCATION: http://x/\r\n"), None);
        assert_eq!(location(&[0xff, 0xfe]), None);
    }
}

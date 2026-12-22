//! Reads the status of a FRITZ!Box through TR-064, the interface its own apps
//! use. Read only.
//!
//! The password goes through an encrypted connection to the router and nowhere
//! else. It is tried once.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use super::soap::{Device, SoapError, http};
use crate::client::{Address, Login};
use crate::tls::{Fingerprint, Pin};

const PORT: u16 = 49000;
const PREFIX: &str = "urn:dslforum-org:service:";

/// What the router told. `None` means it didn't say, not that all is well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "FritzboxStatus"))]
pub struct Status {
    pub model: String,
    pub version: Option<String>,
    /// Whether the maker has a newer version.
    pub update_ready: Option<bool>,
    pub wifi: Vec<WifiStatus>,
    /// Whether the router's own pages can be opened from the internet.
    pub open_to_internet: Option<bool>,
    /// Whether devices may open ports by themselves.
    pub upnp: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct WifiStatus {
    pub name: String,
    pub on: bool,
    pub security: WifiProtection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub enum WifiProtection {
    /// Anybody can join and listen.
    None,
    /// WEP or the first WPA. Both have been broken for years.
    Outdated,
    Good,
    Unknown,
}

impl WifiProtection {
    fn read(kind: Option<&str>) -> Self {
        match kind {
            Some("None" | "Basic+None") => Self::None,
            Some("Basic" | "WPA" | "WPAand11i") => Self::Outdated,
            Some("11i" | "WPA2" | "WPA3" | "11iandWPA3" | "OWE" | "OWETrans") => Self::Good,
            _ => Self::Unknown,
        }
    }
}

/// Reads the status. `known` is the fingerprint from the first time; the
/// second value is the one to remember.
pub fn status(
    ip: IpAddr,
    login: &Login,
    known: Option<Fingerprint>,
) -> Result<(Status, Option<Fingerprint>), SoapError> {
    status_at(ip, PORT, login, known)
}

fn status_at(
    ip: IpAddr,
    port: u16,
    login: &Login,
    known: Option<Fingerprint>,
) -> Result<(Status, Option<Fingerprint>), SoapError> {
    let at = Address::with_port(ip, port).map_err(|_| SoapError::NotAtHome)?;

    // Without a login the router only tells its port for encrypted requests.
    let plain = Device::open(http().build()?, &format!("http://{at}/tr64desc.xml"), ip)?;
    let info = plain.service(&format!("{PREFIX}DeviceInfo:"))?;
    let secure: u16 = plain
        .call(info, "GetSecurityPort", &[], None)?
        .number("NewSecurityPort")
        .ok_or(SoapError::NotOffered)?;
    let at = Address::with_port(ip, secure).map_err(|_| SoapError::NotAtHome)?;

    let pin = Pin::new(known);
    let tls = pin.client_config().map_err(|_| SoapError::Unreadable)?;
    let https = http().https_only(true).tls_backend_preconfigured(tls).build()?;
    let base = if secure == 443 { format!("{at}:443") } else { at.to_string() };
    let device = Device::open(https, &format!("https://{base}/tr64desc.xml"), ip)?;

    let info = device.service(&format!("{PREFIX}DeviceInfo:"))?;
    // The first call with the password. If that is wrong, everything stops.
    let about = device.call(info, "GetInfo", &[], Some(login))?;

    // The rest depends on the model and on what this user may see.
    let ask = |service: &str, action: &str| {
        let service = device.service(&format!("{PREFIX}{service}:")).ok()?;
        device.call(service, action, &[], Some(login)).ok()
    };
    let version = ask("UserInterface", "GetInfo");
    let remote = ask("X_AVM-DE_RemoteAccess", "GetInfo");
    let upnp = ask("X_AVM-DE_UPnP", "GetInfo");

    let mut wifi = Vec::new();
    let radios = format!("{PREFIX}WLANConfiguration:");
    for service in device.services.iter().filter(|s| s.kind.starts_with(&radios)) {
        let Ok(answer) = device.call(service, "GetInfo", &[], Some(login)) else { continue };
        if let (Some(name), Some(on)) = (answer.get("NewSSID"), answer.flag("NewEnable")) {
            let security = WifiProtection::read(answer.get("NewBeaconType"));
            wifi.push(WifiStatus { name: name.to_owned(), on, security });
        }
    }

    let status = Status {
        model: about.get("NewModelName").unwrap_or(&device.model).to_owned(),
        version: about.get("NewSoftwareVersion").map(str::to_owned),
        update_ready: version.and_then(|a| a.flag("NewUpgradeAvailable")),
        wifi,
        open_to_internet: remote.and_then(|a| a.flag("NewEnabled")),
        upnp: upnp.and_then(|a| a.flag("NewEnable")),
    };
    Ok((status, pin.fingerprint()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use hu_crypto::login::digest_login_md5;

    const SERVICES: [&str; 5] = [
        "DeviceInfo:1",
        "UserInterface:1",
        "WLANConfiguration:1",
        "WLANConfiguration:2",
        "X_AVM-DE_RemoteAccess:1",
    ];

    /// A stand-in for a FRITZ!Box with the password "right". Counts the wrong
    /// tries.
    struct Emulator {
        port: u16,
        wrong_tries: Arc<AtomicU32>,
    }

    impl Emulator {
        fn start() -> Self {
            let plain = TcpListener::bind("127.0.0.1:0").unwrap();
            let secure = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = plain.local_addr().unwrap().port();
            let secure_port = secure.local_addr().unwrap().port();
            let wrong_tries = Arc::new(AtomicU32::new(0));

            let key = rcgen::generate_simple_self_signed(["fritz.box".to_owned()]).unwrap();
            let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![key.cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::Pkcs8(key.signing_key.serialize_der().into()),
            )
            .unwrap();
            let tls = Arc::new(tls);

            let count = wrong_tries.clone();
            std::thread::spawn(move || {
                for stream in plain.incoming() {
                    serve(stream.unwrap(), secure_port, false, &count);
                }
            });
            let count = wrong_tries.clone();
            std::thread::spawn(move || {
                for stream in secure.incoming() {
                    let session = rustls::ServerConnection::new(tls.clone()).unwrap();
                    let stream = rustls::StreamOwned::new(session, stream.unwrap());
                    serve(stream, secure_port, true, &count);
                }
            });
            Self { port, wrong_tries }
        }

        fn ask(&self, password: &str, known: Option<Fingerprint>) -> Asked {
            let login = Login::new("admin", password);
            status_at("127.0.0.1".parse().unwrap(), self.port, &login, known)
        }
    }

    type Asked = Result<(Status, Option<Fingerprint>), SoapError>;

    fn serve(stream: impl Read + Write, secure_port: u16, encrypted: bool, wrong: &AtomicU32) {
        let mut stream = BufReader::new(stream);
        let (mut size, mut head) = (0, String::new());
        loop {
            let mut line = String::new();
            if stream.read_line(&mut line).is_err() || line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                size = n.trim().parse().unwrap();
            }
            head += &line;
        }
        let mut body = vec![0; size];
        if stream.read_exact(&mut body).is_err() {
            return;
        }
        let (code, extra, text) = answer(&head, secure_port, encrypted, wrong);
        let _ = write!(
            stream.get_mut(),
            "HTTP/1.1 {code} X\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{text}",
            text.len()
        );
        let _ = stream.get_mut().flush();
    }

    fn answer(
        head: &str,
        secure_port: u16,
        encrypted: bool,
        wrong: &AtomicU32,
    ) -> (u16, String, String) {
        if head.starts_with("GET /tr64desc.xml") {
            let services: String = SERVICES
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    format!(
                        "<service><serviceType>urn:dslforum-org:service:{s}</serviceType>\
                         <controlURL>/upnp/control/{i}</controlURL></service>"
                    )
                })
                .collect();
            let text = format!("<root><modelName>FRITZ!Box</modelName>{services}</root>");
            return (200, String::new(), text);
        }
        let line = head.lines().find(|l| l.to_ascii_lowercase().starts_with("soapaction:"));
        let action = line.unwrap().trim_end_matches(['"', '\r']).rsplit_once('#').unwrap().1;
        let reply = |values: String| {
            (200, String::new(), format!("<e><{action}Response>{values}</{action}Response></e>"))
        };
        if action == "GetSecurityPort" {
            return reply(format!("<NewSecurityPort>{secure_port}</NewSecurityPort>"));
        }

        assert!(encrypted, "asked for {action} without encryption");
        let path = head.split(' ').nth(1).unwrap();
        let hash = |t: String| digest_login_md5(&t);
        let sent = head.lines().find(|l| l.to_ascii_lowercase().starts_with("authorization:"));
        let Some(sent) = sent else {
            let ask = "www-authenticate: Digest realm=\"HTTPS Access\",nonce=\"4F1D\",\
                       algorithm=MD5,qop=\"auth\"\r\n";
            return (401, ask.to_owned(), String::new());
        };
        let cnonce = sent.split("cnonce=\"").nth(1).unwrap().split('"').next().unwrap();
        let who = hash("admin:HTTPS Access:right".to_owned());
        let what = hash(format!("POST:{path}"));
        let right = hash(format!("{who}:4F1D:00000001:{cnonce}:auth:{what}"));
        if !sent.contains(&right) {
            wrong.fetch_add(1, Ordering::SeqCst);
            return (
                401,
                "www-authenticate: Digest realm=\"x\",nonce=\"y\"\r\n".into(),
                String::new(),
            );
        }
        let wifi = |name: &str, kind: &str| {
            format!(
                "<NewEnable>1</NewEnable><NewSSID>{name}</NewSSID>\
                 <NewBeaconType>{kind}</NewBeaconType>"
            )
        };
        reply(match path.rsplit('/').next().unwrap() {
            "0" => "<NewModelName>FRITZ!Box 7590</NewModelName>\
                    <NewSoftwareVersion>154.08.02</NewSoftwareVersion>"
                .to_owned(),
            "1" => "<NewUpgradeAvailable>1</NewUpgradeAvailable>".to_owned(),
            "2" => wifi("Home", "11iandWPA3"),
            "3" => wifi("Old", "WPA"),
            _ => "<NewEnabled>0</NewEnabled>".to_owned(),
        })
    }

    #[test]
    fn reads_the_status() {
        let (status, fingerprint) = Emulator::start().ask("right", None).unwrap();
        assert!(fingerprint.is_some());
        assert_eq!(status.model, "FRITZ!Box 7590");
        assert_eq!(status.update_ready, Some(true));
        assert_eq!(status.open_to_internet, Some(false));
        // This box has no such service. That is not the same as "off".
        assert_eq!(status.upnp, None);
        let wifi: Vec<_> = status.wifi.iter().map(|w| (w.name.as_str(), w.security)).collect();
        assert_eq!(wifi, [("Home", WifiProtection::Good), ("Old", WifiProtection::Outdated)]);
    }

    #[test]
    fn a_wrong_password_is_tried_once() {
        let router = Emulator::start();
        assert!(matches!(router.ask("wrong", None), Err(SoapError::WrongPassword)));
        assert_eq!(router.wrong_tries.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_swapped_router_never_sees_the_password() {
        let (_, known) = Emulator::start().ask("right", None).unwrap();
        let other = Emulator::start();
        assert!(matches!(other.ask("wrong", known), Err(SoapError::NoAnswer(_))));
        assert_eq!(other.wrong_tries.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unknown_wifi_protection_is_not_called_good() {
        assert_eq!(WifiProtection::read(Some("SomethingNew")), WifiProtection::Unknown);
        assert_eq!(WifiProtection::read(None), WifiProtection::Unknown);
        assert_eq!(WifiProtection::read(Some("None")), WifiProtection::None);
    }
}

//! UPnP's way of calling a device: XML over HTTP.

use std::collections::HashMap;
use std::fmt::Write;
use std::io::Read;
use std::net::IpAddr;
use std::time::Duration;

use hu_crypto::keys::random_array;
use hu_crypto::login::digest_login_md5 as md5;
use reqwest::blocking::{Client, ClientBuilder};
use reqwest::{StatusCode, Url};

use crate::client::{Address, Login};

const MAX_ANSWER: u64 = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SoapError {
    #[error("the router doesn't answer")]
    NoAnswer(#[from] reqwest::Error),
    #[error("the router's answer is not inside the home network")]
    NotAtHome,
    #[error("the router gave an answer Hüter doesn't understand")]
    Unreadable,
    #[error("the router doesn't offer this")]
    NotOffered,
    #[error("the router wants a user name and password")]
    NeedsLogin,
    #[error("the user name or password is wrong")]
    WrongPassword,
    /// The router understood and said no. The numbers are from the UPnP
    /// standard.
    #[error("the router said no (code {code})")]
    Refused { code: u32 },
    #[error(transparent)]
    Crypto(#[from] hu_crypto::CryptoError),
}

#[derive(Debug, Clone)]
pub(crate) struct Service {
    pub kind: String,
    control: Url,
}

/// A device that described itself.
#[derive(Debug)]
pub(crate) struct Device {
    http: Client,
    pub maker: String,
    pub model: String,
    pub services: Vec<Service>,
}

/// An `http` client that stays inside the home.
pub(crate) fn http() -> ClientBuilder {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(12))
}

/// A device may only point to itself. Otherwise anything at home could make
/// this PC send requests to other places.
fn own_address(url: &Url, device: IpAddr) -> Result<(), SoapError> {
    let host: Option<IpAddr> = url.host_str().and_then(|h| h.trim_matches(['[', ']']).parse().ok());
    if host == Some(device) && Address::new(device).is_ok() {
        Ok(())
    } else {
        Err(SoapError::NotAtHome)
    }
}

impl Device {
    /// Reads a device's description. `from` is the address that gave the link.
    pub fn open(http: Client, location: &str, from: IpAddr) -> Result<Self, SoapError> {
        let location = Url::parse(location).map_err(|_| SoapError::Unreadable)?;
        own_address(&location, from)?;
        let text = read(http.get(location.clone()).send()?.error_for_status()?)?;
        // This parser refuses document types, so an answer can't expand into
        // gigabytes or name files on this PC.
        let xml = roxmltree::Document::parse(&text).map_err(|_| SoapError::Unreadable)?;
        let first = |name: &str| {
            xml.descendants()
                .find(|n| n.has_tag_name_local(name))
                .and_then(|n| n.text())
                .map(clean)
                .unwrap_or_default()
        };
        let base = Url::parse(&first("URLBase")).unwrap_or(location);

        let mut services = Vec::new();
        for node in xml.descendants().filter(|n| n.has_tag_name_local("service")) {
            let part = |name: &str| {
                node.children().find(|n| n.has_tag_name_local(name)).and_then(|n| n.text())
            };
            let (Some(kind), Some(control)) = (part("serviceType"), part("controlURL")) else {
                continue;
            };
            let control = base.join(control.trim()).map_err(|_| SoapError::Unreadable)?;
            own_address(&control, from)?;
            services.push(Service { kind: kind.trim().to_owned(), control });
        }
        Ok(Self { http, maker: first("manufacturer"), model: first("modelName"), services })
    }

    /// The first service whose type starts with `kind`, which leaves out the
    /// version at the end.
    pub fn service(&self, kind: &str) -> Result<&Service, SoapError> {
        self.services.iter().find(|s| s.kind.starts_with(kind)).ok_or(SoapError::NotOffered)
    }

    pub fn call(
        &self,
        service: &Service,
        action: &str,
        args: &[(&str, &str)],
        login: Option<&Login>,
    ) -> Result<Answer, SoapError> {
        let mut body = String::from(
            "<?xml version=\"1.0\"?>\r\n<s:Envelope \
             xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>",
        );
        let _ = write!(body, "<u:{action} xmlns:u=\"{}\">", escape(&service.kind));
        for (name, value) in args {
            let _ = write!(body, "<{name}>{}</{name}>", escape(value));
        }
        let _ = write!(body, "</u:{action}></s:Body></s:Envelope>");

        let send = |authorization: Option<String>| {
            let mut request = self
                .http
                .post(service.control.clone())
                .header("content-type", "text/xml; charset=\"utf-8\"")
                .header("soapaction", format!("\"{}#{action}\"", service.kind))
                .body(body.clone());
            if let Some(value) = authorization {
                request = request.header("authorization", value);
            }
            request.send()
        };

        let mut answer = send(None)?;
        if answer.status() == StatusCode::UNAUTHORIZED {
            let login = login.ok_or(SoapError::NeedsLogin)?;
            let challenge = answer
                .headers()
                .get_all("www-authenticate")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .find_map(Challenge::parse)
                .ok_or(SoapError::Unreadable)?;
            let nonce: [u8; 8] = random_array()?;
            let header = challenge.answer(login, "POST", service.control.path(), &hex(&nonce));
            answer = send(Some(header))?;
            // One try. Routers lock people out after a few wrong passwords.
            if answer.status() == StatusCode::UNAUTHORIZED {
                return Err(SoapError::WrongPassword);
            }
        }
        let status = answer.status();
        Answer::read(&read(answer)?, action, status)
    }
}

/// The values a device answered with.
#[derive(Debug)]
pub(crate) struct Answer(HashMap<String, String>);

impl Answer {
    fn read(text: &str, action: &str, status: StatusCode) -> Result<Self, SoapError> {
        let xml = roxmltree::Document::parse(text).map_err(|_| SoapError::Unreadable)?;
        let wanted = format!("{action}Response");
        if let Some(node) = xml.descendants().find(|n| n.has_tag_name_local(&wanted)) {
            return Ok(Self(
                node.children()
                    .filter(|n| n.is_element())
                    .map(|n| (n.tag_name().name().to_owned(), clean(n.text().unwrap_or_default())))
                    .collect(),
            ));
        }
        let code = xml
            .descendants()
            .find(|n| n.has_tag_name_local("errorCode"))
            .and_then(|n| n.text()?.trim().parse().ok());
        match code {
            Some(code) => Err(SoapError::Refused { code }),
            None if status == StatusCode::FORBIDDEN => Err(SoapError::WrongPassword),
            None => Err(SoapError::Unreadable),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str).filter(|v| !v.is_empty())
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.get(name)?.parse().ok()
    }

    /// UPnP writes yes and no as `1` and `0`, or as words.
    pub fn flag(&self, name: &str) -> Option<bool> {
        match self.get(name)?.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => Some(true),
            "0" | "false" | "no" => Some(false),
            _ => None,
        }
    }
}

trait LocalName {
    fn has_tag_name_local(&self, name: &str) -> bool;
}

impl LocalName for roxmltree::Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

fn read(answer: reqwest::blocking::Response) -> Result<String, SoapError> {
    let mut out = Vec::new();
    answer.take(MAX_ANSWER + 1).read_to_end(&mut out).map_err(|_| SoapError::Unreadable)?;
    if out.len() as u64 > MAX_ANSWER {
        return Err(SoapError::Unreadable);
    }
    String::from_utf8(out).map_err(|_| SoapError::Unreadable)
}

/// Names from other devices end up on screens and terminals.
fn clean(text: &str) -> String {
    text.trim().chars().filter(|c| !c.is_control()).take(200).collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// HTTP digest login (RFC 7616). MD5 is what these routers offer. It is only
/// used inside an encrypted connection.
#[derive(Debug, PartialEq, Eq)]
struct Challenge {
    realm: String,
    nonce: String,
    opaque: Option<String>,
    qop: bool,
}

impl Challenge {
    fn parse(header: &str) -> Option<Self> {
        let fields = header.trim().strip_prefix("Digest ")?;
        let mut found = HashMap::new();
        let mut rest = fields;
        while let Some((name, after)) = rest.split_once('=') {
            let (value, next) = match after.strip_prefix('"') {
                Some(quoted) => quoted.split_once('"')?,
                None => after.split_once(',').unwrap_or((after, "")),
            };
            found.insert(name.trim_matches([' ', ',']).to_ascii_lowercase(), value.trim());
            rest = next;
        }
        if found.get("algorithm").is_some_and(|a| !a.eq_ignore_ascii_case("MD5")) {
            return None;
        }
        let safe = |s: &&str| !s.contains(['\\', '\r', '\n']);
        Some(Self {
            realm: (*found.get("realm").filter(|s| safe(s))?).to_owned(),
            nonce: (*found.get("nonce").filter(|s| safe(s))?).to_owned(),
            opaque: found.get("opaque").filter(|s| safe(s)).map(|s| (*s).to_owned()),
            qop: found.get("qop").is_some_and(|q| q.split(',').any(|q| q.trim() == "auth")),
        })
    }

    fn answer(&self, login: &Login, method: &str, path: &str, cnonce: &str) -> String {
        let user = login.username.replace(['"', '\\'], "");
        let who = md5(&format!("{user}:{}:{}", self.realm, *login.password));
        let what = md5(&format!("{method}:{path}"));
        let mut header = format!(
            "Digest username=\"{user}\", realm=\"{}\", nonce=\"{}\", uri=\"{path}\", ",
            self.realm, self.nonce
        );
        if self.qop {
            let proof = md5(&format!("{who}:{}:00000001:{cnonce}:auth:{what}", self.nonce));
            let _ = write!(
                header,
                "qop=auth, nc=00000001, cnonce=\"{cnonce}\", response=\"{proof}\", algorithm=MD5"
            );
        } else {
            let proof = md5(&format!("{who}:{}:{what}", self.nonce));
            let _ = write!(header, "response=\"{proof}\", algorithm=MD5");
        }
        if let Some(opaque) = &self.opaque {
            let _ = write!(header, ", opaque=\"{opaque}\"");
        }
        header
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_matches_the_example_in_the_standard() {
        let challenge = Challenge::parse(
            "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", \
             nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", \
             opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
        )
        .unwrap();
        let login = Login::new("Mufasa", "Circle Of Life");
        let header = challenge.answer(&login, "GET", "/dir/index.html", "0a4f113b");
        assert!(header.contains("response=\"6629fae49393a05397450978507c4ef1\""), "{header}");
        assert!(!header.contains("Circle"));
    }

    #[test]
    fn a_device_can_only_point_to_itself() {
        let router: IpAddr = "192.168.1.1".parse().unwrap();
        let ok = |url: &str| own_address(&Url::parse(url).unwrap(), router).is_ok();
        assert!(ok("http://192.168.1.1:5000/x"));
        for bad in ["http://192.168.1.7/x", "http://localhost/x", "http://example.org/x"] {
            assert!(!ok(bad), "{bad}");
        }
        let outside: IpAddr = "198.51.100.7".parse().unwrap();
        assert!(own_address(&Url::parse("http://198.51.100.7/").unwrap(), outside).is_err());
    }

    #[test]
    fn reads_values_and_refusals() {
        let ok = r#"<s:Envelope xmlns:s="s"><s:Body><u:GetResponse xmlns:u="u"><NewA> 1 </NewA>
            <NewB/></u:GetResponse></s:Body></s:Envelope>"#;
        let answer = Answer::read(ok, "Get", StatusCode::OK).unwrap();
        assert_eq!(answer.flag("NewA"), Some(true));
        assert_eq!(answer.get("NewB"), None);

        let no = "<a><detail><UPnPError><errorCode>713</errorCode></UPnPError></detail></a>";
        let refused = Answer::read(no, "Get", StatusCode::INTERNAL_SERVER_ERROR);
        assert!(matches!(refused, Err(SoapError::Refused { code: 713 })));
    }

    #[test]
    fn refuses_documents_that_expand() {
        let bomb = "<!DOCTYPE a [<!ENTITY b \"xx\">]><a>&b;</a>";
        assert!(matches!(Answer::read(bomb, "Get", StatusCode::OK), Err(SoapError::Unreadable)));
    }
}

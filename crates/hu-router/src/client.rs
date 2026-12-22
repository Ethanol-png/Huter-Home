//! The connection to an OpenWrt router: `ubus` calls over HTTPS.
//!
//! This is the same interface OpenWrt's own web page uses, so it works on a
//! standard OpenWrt install, with or without the Hüter agent.

use std::fmt;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::tls::{Fingerprint, Pin};

/// The router stops its own commands after 30 seconds.
const TIMEOUT: Duration = Duration::from_secs(40);
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const NO_SESSION: &str = "00000000000000000000000000000000";
const MAX_BACKUP: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("{0} is not an address inside a home network")]
    NotAtHome(IpAddr),
    #[error("{0:?} is not an address like 192.168.1.1")]
    BadAddress(String),
    #[error("the router doesn't answer")]
    NoAnswer(#[source] reqwest::Error),
    #[error("this is not the router Hüter knows: its certificate changed")]
    WrongCertificate,
    #[error("the user name or password is wrong")]
    WrongPassword,
    #[error("this login may not do that")]
    NotAllowed,
    #[error("the router doesn't know {0}")]
    NotFound(String),
    #[error("the router could not do {call} (code {code})")]
    Failed { call: String, code: i64 },
    #[error("the router gave an answer Hüter doesn't understand")]
    Unreadable,
    #[error("a file can't be read: {0}")]
    File(#[from] std::io::Error),
    #[error("the encrypted connection can't be set up")]
    Tls(#[from] rustls::Error),
}

impl From<reqwest::Error> for ClientError {
    fn from(error: reqwest::Error) -> Self {
        // reqwest hides the reason several layers down.
        let mut source: Option<&dyn std::error::Error> = Some(&error);
        while let Some(e) = source {
            if let Some(rustls::Error::InvalidCertificate(_)) = e.downcast_ref::<rustls::Error>() {
                return Self::WrongCertificate;
            }
            // `io::Error` answers for its inner error, except for its source.
            if let Some(inner) = e.downcast_ref::<std::io::Error>().and_then(|e| e.get_ref())
                && let Some(rustls::Error::InvalidCertificate(_)) =
                    inner.downcast_ref::<rustls::Error>()
            {
                return Self::WrongCertificate;
            }
            source = e.source();
        }
        if error.is_decode() || error.is_status() {
            return Self::Unreadable;
        }
        Self::NoAnswer(error)
    }
}

impl ClientError {
    /// Whether trying again in a moment could help.
    pub fn is_no_answer(&self) -> bool {
        matches!(self, Self::NoAnswer(_))
    }
}

/// Where a router is. Only addresses that exist inside homes are accepted, so
/// a typo can't send a password out to the internet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address(SocketAddr);

impl Address {
    pub fn new(ip: IpAddr) -> Result<Self, ClientError> {
        Self::with_port(ip, 443)
    }

    pub fn with_port(ip: IpAddr, port: u16) -> Result<Self, ClientError> {
        let home = match ip {
            IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
            IpAddr::V6(v6) => {
                v6.is_unique_local() || v6.is_unicast_link_local() || v6.is_loopback()
            }
        };
        if home { Ok(Self(SocketAddr::new(ip, port))) } else { Err(ClientError::NotAtHome(ip)) }
    }

    pub fn ip(&self) -> IpAddr {
        self.0.ip()
    }

    fn url(&self, path: &str) -> String {
        format!("https://{}/{path}", self.0)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.port() == 443 { self.ip().fmt(f) } else { self.0.fmt(f) }
    }
}

/// `192.168.1.1`, or `192.168.1.1:8443` for a port of its own.
impl std::str::FromStr for Address {
    type Err = ClientError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if let Ok(ip) = text.parse() {
            return Self::new(ip);
        }
        let at: SocketAddr = text.parse().map_err(|_| ClientError::BadAddress(text.to_owned()))?;
        Self::with_port(at.ip(), at.port())
    }
}

#[derive(Clone)]
pub struct Login {
    pub username: String,
    pub password: Zeroizing<String>,
}

impl Login {
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self { username: username.into(), password: Zeroizing::new(password.into()) }
    }
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Login").field("username", &self.username).finish_non_exhaustive()
    }
}

/// One router and one login.
#[derive(Debug)]
pub struct Client {
    http: reqwest::blocking::Client,
    pin: std::sync::Arc<Pin>,
    address: Address,
    login: Login,
    session: Mutex<Option<String>>,
}

impl Client {
    /// `known` is the fingerprint from the first contact. Without it, whatever
    /// certificate the router shows now is remembered.
    pub fn new(
        address: Address,
        login: Login,
        known: Option<Fingerprint>,
    ) -> Result<Self, ClientError> {
        let pin = Pin::new(known);
        let http = reqwest::blocking::Client::builder()
            .tls_backend_preconfigured(pin.client_config()?)
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(TIMEOUT)
            // The router closes idle connections when its web server restarts.
            .pool_max_idle_per_host(0)
            .build()?;
        Ok(Self { http, pin, address, login, session: Mutex::new(None) })
    }

    pub fn address(&self) -> Address {
        self.address
    }

    /// The certificate seen, once there was a connection.
    pub fn fingerprint(&self) -> Option<Fingerprint> {
        self.pin.fingerprint()
    }

    /// The same router and login at another address, after its address changed.
    pub fn moved_to(&self, ip: IpAddr) -> Result<Self, ClientError> {
        Self::new(
            Address::with_port(ip, self.address.0.port())?,
            self.login.clone(),
            self.fingerprint(),
        )
    }

    pub fn with_login(&self, login: Login) -> Result<Self, ClientError> {
        Self::new(self.address, login, self.fingerprint())
    }

    pub fn log_in(&self) -> Result<(), ClientError> {
        self.new_session().map(drop)
    }

    /// Calls one `ubus` method and logs in first when needed.
    pub fn call<T: DeserializeOwned>(
        &self,
        object: &str,
        method: &str,
        args: Value,
    ) -> Result<T, ClientError> {
        let value = match self.raw_call(&self.session()?, object, method, &args) {
            // Sessions end after five minutes without use, and when the
            // router restarts.
            Err(ClientError::NotAllowed) => {
                self.raw_call(&self.new_session()?, object, method, &args)?
            }
            other => other?,
        };
        serde_json::from_value(value).map_err(|_| ClientError::Unreadable)
    }

    fn session(&self) -> Result<String, ClientError> {
        let current = self.session.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match current {
            Some(id) => Ok(id),
            None => self.new_session(),
        }
    }

    fn new_session(&self) -> Result<String, ClientError> {
        #[derive(serde::Deserialize)]
        struct Session {
            ubus_rpc_session: String,
        }
        let args = json!({ "username": self.login.username, "password": *self.login.password });
        let value = self.raw_call(NO_SESSION, "session", "login", &args).map_err(|e| match e {
            ClientError::NotAllowed => ClientError::WrongPassword,
            other => other,
        })?;
        let session: Session =
            serde_json::from_value(value).map_err(|_| ClientError::Unreadable)?;
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(session.ubus_rpc_session.clone());
        Ok(session.ubus_rpc_session)
    }

    fn raw_call(
        &self,
        session: &str,
        object: &str,
        method: &str,
        args: &Value,
    ) -> Result<Value, ClientError> {
        let request = json!({
            "jsonrpc": "2.0", "id": 1, "method": "call",
            "params": [session, object, method, args],
        });
        let answer: Value = self
            .http
            .post(self.address.url("ubus"))
            .json(&request)
            .send()?
            .error_for_status()?
            .json()?;
        read_answer(answer, object, method)
    }

    /// Sends a file to the router. Returns the SHA-256 of what arrived there.
    pub fn upload(
        &self,
        content: impl Read + Send + 'static,
        size: u64,
        to: &str,
    ) -> Result<[u8; 32], ClientError> {
        #[derive(serde::Deserialize)]
        struct Received {
            size: u64,
            sha256sum: String,
        }
        // The field order matters to the router.
        let form = reqwest::blocking::multipart::Form::new()
            .text("sessionid", self.new_session()?)
            .text("filename", to.to_owned())
            .text("filemode", "0600")
            .part(
                "filedata",
                reqwest::blocking::multipart::Part::reader_with_length(content, size)
                    .file_name("upload"),
            );
        let received: Received = self
            .http
            .post(self.address.url("cgi-bin/cgi-upload"))
            .timeout(UPLOAD_TIMEOUT)
            .multipart(form)
            .send()?
            .error_for_status()?
            .json()?;
        let sum: Fingerprint = received.sha256sum.parse().map_err(|_| ClientError::Unreadable)?;
        if received.size != size {
            return Err(ClientError::Unreadable);
        }
        Ok(sum.into_bytes())
    }

    /// The router's own settings backup, a `.tar.gz`. Only returns whole files.
    pub fn download_backup(&self) -> Result<Vec<u8>, ClientError> {
        // The web server restarts shortly after some changes and cuts off
        // whatever it was sending.
        for _ in 0..2 {
            match self.try_download_backup() {
                Err(ClientError::NoAnswer(_) | ClientError::Unreadable) => {
                    std::thread::sleep(Duration::from_secs(3));
                }
                other => return other,
            }
        }
        self.try_download_backup()
    }

    fn try_download_backup(&self) -> Result<Vec<u8>, ClientError> {
        let session = self.new_session()?;
        let answer = self
            .http
            .post(self.address.url("cgi-bin/cgi-backup"))
            .timeout(UPLOAD_TIMEOUT)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(format!("sessionid={session}"))
            .send()?
            .error_for_status()?;
        let mut out = Vec::new();
        answer.take(MAX_BACKUP + 1).read_to_end(&mut out).map_err(|_| ClientError::Unreadable)?;
        if out.len() as u64 > MAX_BACKUP || !is_whole_gzip(&out) {
            return Err(ClientError::Unreadable);
        }
        Ok(out)
    }

    /// Runs one of the commands OpenWrt allows its own web page to run.
    pub(crate) fn exec(&self, command: &str, params: &[&str]) -> Result<Output, ClientError> {
        self.call("file", "exec", json!({ "command": command, "params": params }))
    }
}

/// Unpacks everything once, because the checksum is at the end.
fn is_whole_gzip(data: &[u8]) -> bool {
    std::io::copy(&mut flate2::read::GzDecoder::new(data), &mut std::io::sink())
        .is_ok_and(|size| size > 0)
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct Output {
    pub code: i64,
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
}

/// `{"result": [0, {...}]}`, `{"result": [6]}` or `{"error": {...}}`.
fn read_answer(mut answer: Value, object: &str, method: &str) -> Result<Value, ClientError> {
    if let Some(error) = answer.get("error") {
        return Err(match error.get("code").and_then(Value::as_i64) {
            Some(-32002) => ClientError::NotAllowed,
            Some(-32000) => ClientError::NotFound(object.to_owned()),
            code => ClientError::Failed {
                call: format!("{object} {method}"),
                code: code.unwrap_or_default(),
            },
        });
    }
    let result = answer.get_mut("result").and_then(Value::as_array_mut);
    let result = result.ok_or(ClientError::Unreadable)?;
    match result.first().and_then(Value::as_i64) {
        Some(0) => Ok(result.get_mut(1).map_or(json!({}), Value::take)),
        Some(6) => Err(ClientError::NotAllowed),
        Some(3 | 4) => Err(ClientError::NotFound(format!("{object} {method}"))),
        Some(code) => Err(ClientError::Failed { call: format!("{object} {method}"), code }),
        None => Err(ClientError::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_inside_a_home_are_accepted() {
        for ip in ["192.168.1.1", "10.0.0.1", "172.31.0.1", "fe80::1", "fd00::1"] {
            assert!(Address::new(ip.parse().unwrap()).is_ok(), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2001:db8::1", "0.0.0.0"] {
            assert!(Address::new(ip.parse().unwrap()).is_err(), "{ip}");
        }
    }

    #[test]
    fn addresses_read_back_as_they_were_written() {
        for text in ["192.168.1.1", "10.0.0.1:8443", "fd00::1"] {
            assert_eq!(text.parse::<Address>().unwrap().to_string(), text);
        }
        assert!("router.example".parse::<Address>().is_err());
    }

    #[test]
    fn reads_every_kind_of_answer() {
        let read = |v| read_answer(v, "hueter", "info");
        assert_eq!(read(json!({"result": [0, {"a": 1}]})).unwrap(), json!({"a": 1}));
        assert_eq!(read(json!({"result": [0]})).unwrap(), json!({}));
        assert!(matches!(read(json!({"result": [6]})), Err(ClientError::NotAllowed)));
        assert!(matches!(read(json!({"error": {"code": -32002}})), Err(ClientError::NotAllowed)));
        assert!(matches!(read(json!({"error": {"code": -32000}})), Err(ClientError::NotFound(_))));
        for odd in [json!(null), json!({}), json!({"result": []}), json!({"result": ["x"]})] {
            assert!(matches!(read(odd), Err(ClientError::Unreadable)));
        }
    }

    #[test]
    fn a_backup_that_was_cut_off_is_noticed() {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(b"settings").unwrap();
        let whole = gz.finish().unwrap();
        assert!(is_whole_gzip(&whole));
        assert!(!is_whole_gzip(&whole[..whole.len() - 3]));
        assert!(!is_whole_gzip(b"<html>error</html>"));
        assert!(!is_whole_gzip(b""));
    }

    #[test]
    fn passwords_stay_out_of_debug_output() {
        assert!(!format!("{:?}", Login::new("root", "secret")).contains("secret"));
    }
}

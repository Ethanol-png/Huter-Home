//! Which test server to use.

use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls_platform_verifier::BuilderVerifierExt;
use serde::Deserialize;
use tungstenite::http::Uri;

use crate::{Agreed, SpeedError};

const LOCATE: &str = "https://locate.measurementlab.net/v2/nearest/ndt/ndt7?client_name=huter-home";

/// A server that speaks ndt7.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub place: String,
    pub(crate) download: Uri,
    pub(crate) upload: Uri,
}

#[derive(Deserialize)]
struct Nearest {
    #[serde(default)]
    results: Vec<Found>,
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    location: Option<Location>,
    urls: std::collections::HashMap<String, String>,
}

#[derive(Deserialize)]
struct Location {
    #[serde(default)]
    city: String,
    #[serde(default)]
    country: String,
}

/// Asks M-Lab for a free server nearby. `Agreed` is the proof that the person
/// knows that M-Lab publishes the result with their IP address.
pub fn find_server(_: &Agreed) -> Result<Server, SpeedError> {
    let failed = |e: reqwest::Error| SpeedError::NoConnection(e.without_url().to_string());
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(USER_AGENT)
        .build()
        .map_err(failed)?;
    let answer = client.get(LOCATE).send().map_err(failed)?;
    // 204 and 429 are M-Lab's ways to say "not now".
    if [204, 429].contains(&answer.status().as_u16()) {
        return Err(SpeedError::NoServer);
    }
    let text = answer.error_for_status().and_then(|a| a.text()).map_err(failed)?;
    pick(&text)
}

pub(crate) const USER_AGENT: &str = concat!("huter-home/", env!("CARGO_PKG_VERSION"));

/// The first one is the nearest. Only encrypted addresses count.
fn pick(answer: &str) -> Result<Server, SpeedError> {
    let nearest: Nearest =
        serde_json::from_str(answer).map_err(|e| SpeedError::BadAnswer(e.to_string()))?;
    nearest
        .results
        .into_iter()
        .find_map(|found| {
            let url = |path: &str| {
                let url: Uri = found.urls.get(&format!("wss:///ndt/v7/{path}"))?.parse().ok()?;
                (url.scheme_str() == Some("wss")).then_some(url)
            };
            let (download, upload) = (url("download")?, url("upload")?);
            let place = found.location.map(|l| [l.city, l.country]).unwrap_or_default();
            let place: Vec<_> = place.into_iter().filter(|part| !part.is_empty()).collect();
            Some(Server { place: place.join(", "), download, upload })
        })
        .ok_or(SpeedError::NoServer)
}

impl Server {
    /// A server of your own, such as `ws://192.168.1.5:80`.
    pub fn at(base: &str) -> Result<Self, SpeedError> {
        let url = |path: &str| {
            format!("{}/ndt/v7/{path}", base.trim_end_matches('/'))
                .parse()
                .map_err(|_| SpeedError::BadAnswer("this isn't an address".to_owned()))
        };
        Ok(Self { place: base.to_owned(), download: url("download")?, upload: url("upload")? })
    }

    pub(crate) fn encrypted(&self) -> bool {
        self.download.scheme_str() == Some("wss")
    }

    pub(crate) fn host(&self) -> Result<&str, SpeedError> {
        let host = self.download.host();
        host.ok_or_else(|| SpeedError::BadAnswer("the server has no name".to_owned()))
    }

    /// Looked up once, so that every part of the test uses the same path.
    pub(crate) fn address(&self) -> Result<SocketAddr, SpeedError> {
        let port = self.download.port_u16().unwrap_or(if self.encrypted() { 443 } else { 80 });
        let host = self.host()?.trim_matches(['[', ']']);
        (host, port)
            .to_socket_addrs()
            .map_err(|e| SpeedError::NoConnection(e.to_string()))?
            .next()
            .ok_or_else(|| SpeedError::NoConnection("the server has no address".to_owned()))
    }
}

/// Checks certificates the way the operating system does.
pub(crate) fn tls() -> Result<Arc<rustls::ClientConfig>, SpeedError> {
    let failed = |e: rustls::Error| SpeedError::NoConnection(e.to_string());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failed)?;
    Ok(Arc::new(builder.with_platform_verifier().map_err(failed)?.with_no_client_auth()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_encrypted_server() {
        let server = pick(
            r#"{"results":[
              {"machine":"a","urls":{"ws:///ndt/v7/download":"ws://a/ndt/v7/download?access_token=x"}},
              {"machine":"b","location":{"city":"Hamburg","country":"DE"},"urls":{
                "wss:///ndt/v7/download":"wss://b.example/ndt/v7/download?access_token=x&index=1",
                "wss:///ndt/v7/upload":"wss://b.example/ndt/v7/upload?access_token=x&index=1"}}]}"#,
        )
        .unwrap();
        assert_eq!(server.place, "Hamburg, DE");
        assert_eq!(server.upload.query(), Some("access_token=x&index=1"));
        assert!(server.encrypted());
    }

    #[test]
    fn no_server_and_nonsense_are_told_apart() {
        assert!(matches!(pick(r#"{"results":[]}"#), Err(SpeedError::NoServer)));
        assert!(matches!(pick("<html>"), Err(SpeedError::BadAnswer(_))));
        let sneaky = r#"{"results":[{"urls":{"wss:///ndt/v7/download":"ws://a/","wss:///ndt/v7/upload":"ws://a/"}}]}"#;
        assert!(matches!(pick(sneaky), Err(SpeedError::NoServer)));
    }

    #[test]
    fn certificates_can_be_checked_here() {
        tls().unwrap();
    }
}

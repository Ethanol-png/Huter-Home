//! What the internet sees of this home: its public address, and the open doors
//! that a public scanner has found there.
//!
//! Both questions tell somebody outside this home's address, so they are only
//! asked after the person said yes.

use std::io::Read;
use std::net::IpAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Country, LookError, connections, country, plain};

/// Cloudflare's page that says who is asking.
const WHO_AM_I: &str = "https://www.cloudflare.com/cdn-cgi/trace";
/// Shodan's free list of open doors on the internet, renewed about weekly. For
/// non-commercial use.
const KNOWN_DOORS: &str = "https://internetdb.shodan.io";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct View {
    pub address: IpAddr,
    pub country: Option<Country>,
    /// Open doors at this address. Empty if the scanner found none.
    pub ports: Vec<u16>,
    /// Known flaws the scanner thinks it saw, such as `CVE-2024-1234`. It
    /// guesses from version numbers, so it can be wrong.
    pub flaws: Vec<String>,
}

#[derive(Deserialize)]
struct Known {
    #[serde(default)]
    ports: Vec<u16>,
    #[serde(default)]
    vulns: Vec<String>,
}

pub fn look() -> Result<View, LookError> {
    look_at(WHO_AM_I, KNOWN_DOORS)
}

fn look_at(who_am_i: &str, known_doors: &str) -> Result<View, LookError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(LookError::from_web)?;
    let get = |url: &str| -> Result<Option<String>, LookError> {
        let answer = client.get(url).send().map_err(LookError::from_web)?;
        // The scanner's way of saying that it knows nothing about an address.
        if answer.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let mut text = String::new();
        answer
            .error_for_status()
            .map_err(LookError::from_web)?
            .take(256 * 1024)
            .read_to_string(&mut text)
            .map_err(LookError::from_body)?;
        Ok(Some(text))
    };
    let page = get(who_am_i)?.ok_or(LookError::BadAnswer)?;
    let address: IpAddr = page
        .lines()
        .find_map(|line| line.strip_prefix("ip="))
        .and_then(|ip| ip.trim().parse().ok())
        .filter(|&ip| cfg!(test) || !connections::at_home(ip))
        .ok_or(LookError::BadAnswer)?;
    let known = match get(&format!("{known_doors}/{address}"))? {
        Some(text) => serde_json::from_str(&text).map_err(|_| LookError::BadAnswer)?,
        None => Known { ports: Vec::new(), vulns: Vec::new() },
    };
    let mut flaws: Vec<String> = known.vulns.iter().take(100).filter_map(|v| plain(v)).collect();
    flaws.sort_unstable();
    Ok(View { address, country: country::country(address), ports: known.ports, flaws })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// A web server that answers `/who` and `/<address>`.
    fn site(known: Option<&'static str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let (code, body) = match (first.contains("/who"), known) {
                    (true, _) => (200, "fl=1\nip=192.0.2.7\nts=1\n"),
                    (false, Some(known)) => (200, known),
                    (false, None) => (404, r#"{"detail":"No information available"}"#),
                };
                write!(
                    stream,
                    "HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        url
    }

    #[test]
    fn lists_what_the_scanner_knows() {
        let url = site(Some(
            r#"{"ip":"192.0.2.7","ports":[80,554],"vulns":["CVE-2024-2","CVE-2024-1"]}"#,
        ));
        let view = look_at(&format!("{url}/who"), &url).unwrap();
        assert_eq!(view.address, IpAddr::from([192, 0, 2, 7]));
        assert_eq!(view.ports, [80, 554]);
        assert_eq!(view.flaws, ["CVE-2024-1", "CVE-2024-2"]);
    }

    #[test]
    fn an_unknown_address_has_no_doors_but_a_broken_answer_is_an_error() {
        let url = site(None);
        assert_eq!(look_at(&format!("{url}/who"), &url).unwrap().ports, Vec::<u16>::new());
        let url = site(Some("<html>"));
        let answer = look_at(&format!("{url}/who"), &url);
        assert_eq!(answer, Err(LookError::BadAnswer));
        let offline = look_at("http://127.0.0.1:9/who", &url);
        assert_eq!(offline, Err(LookError::NoConnection));
    }
}

//! Whether names on the internet are looked up quickly, privately and safely.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use simple_dns::rdata::RData;
use simple_dns::{CLASS, Name, Packet, PacketFlag, QCLASS, QTYPE, Question, RCODE, TYPE};

use crate::{Country, Home, LookError, country, os};

/// Whether Windows encrypts its questions, so that nobody on the way can read
/// or change them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Encryption {
    Always,
    /// Goes back to plain questions when encryption fails.
    WhenPossible,
    Off,
}

/// One server this PC asks for names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Server {
    pub address: IpAddr,
    /// Who runs it, if it is a well-known one.
    pub who: Option<String>,
    /// How long an answer took, in milliseconds. Nothing if none came.
    pub answer_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Report {
    pub servers: Vec<Server>,
    /// Whether looking up a name works at all.
    pub works: bool,
    /// Nothing when Windows couldn't be asked.
    pub encryption: Option<Encryption>,
    /// Whether known bad sites are blocked. Nothing when it couldn't be tested.
    pub filters: Option<bool>,
    /// Whether names that don't exist lead somewhere anyway, as some providers
    /// do to show their own page.
    pub invents_answers: Option<bool>,
    /// The server that really asks the rest of the internet, as the internet
    /// sees it. With a VPN on, this shows whether names go through it.
    pub asked_by: Option<AskedBy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct AskedBy {
    pub address: IpAddr,
    pub country: Option<Country>,
    pub who: Option<String>,
}

/// Names made for this test, each by a different provider. They are harmless,
/// and a filter blocks its own.
const BLOCKED_TEST_NAMES: &[&str] = &["malware.testcategory.com", "isitblocked.org"];
/// Answers without filtering, to tell "blocked" from "no longer exists".
const UNFILTERED: IpAddr = IpAddr::V4(Ipv4Addr::new(9, 9, 9, 10));
/// Answers with the address of whoever asks.
const WHO_ASKS: &str = "whoami.akamai.net";

/// Asks a few harmless questions. Takes up to about five seconds.
pub fn look(home: &Home) -> Report {
    let wait = Duration::from_secs(2);
    thread::scope(|scope| {
        let servers: Vec<_> = home
            .dns
            .iter()
            .map(|&address| {
                scope.spawn(move || Server {
                    address,
                    who: who(address).map(str::to_owned),
                    answer_ms: ask(address, "example.com", TYPE::A, wait)
                        .ok()
                        .map(|a| u32::try_from(a.took.as_millis()).unwrap_or(u32::MAX)),
                })
            })
            .collect();
        let works = resolve("example.com");
        let filters: Vec<_> = BLOCKED_TEST_NAMES
            .iter()
            .map(|name| scope.spawn(move || blocked(resolve(name), || exists(name, wait))))
            .collect();
        let made_up = scope.spawn(|| resolve(&name_nobody_has()));
        let asked_by = resolve(WHO_ASKS).and_then(|found| found.first().copied());

        let works = works.is_some_and(|found| !found.is_empty());
        let filters: Vec<_> = filters.into_iter().map(|f| f.join().ok().flatten()).collect();
        Report {
            servers: servers.into_iter().filter_map(|s| s.join().ok()).collect(),
            works,
            encryption: os::dns_encryption(home).ok(),
            filters: if works { any(&filters) } else { None },
            invents_answers: works
                .then(|| made_up.join().ok())
                .flatten()
                .map(|found| found.is_some_and(|f| !f.is_empty())),
            asked_by: asked_by.filter(|_| works).map(|address| AskedBy {
                address,
                country: country::country(address),
                who: who(address).map(str::to_owned),
            }),
        }
    })
}

/// Yes if one is, no if all could be tested and none is.
fn any(results: &[Option<bool>]) -> Option<bool> {
    if results.contains(&Some(true)) {
        Some(true)
    } else if results.contains(&None) {
        None
    } else {
        Some(false)
    }
}

/// `found` is what this PC gets. A filter answers "no such name" or an address
/// that leads nowhere. Without the name existing elsewhere, that proves nothing.
fn blocked(found: Option<Vec<IpAddr>>, exists: impl FnOnce() -> Option<bool>) -> Option<bool> {
    let leads_somewhere =
        found.is_some_and(|f| f.iter().any(|ip| !ip.is_unspecified() && !ip.is_loopback()));
    if leads_somewhere {
        return Some(false);
    }
    exists().filter(|&exists| exists)
}

fn exists(name: &str, wait: Duration) -> Option<bool> {
    ask(UNFILTERED, name, TYPE::A, wait).ok().map(|answer| !answer.addresses.is_empty())
}

/// The way every app does it, through Windows and its settings. Nothing if the
/// name doesn't exist or nobody answered.
fn resolve(name: &str) -> Option<Vec<IpAddr>> {
    Some((name, 80).to_socket_addrs().ok()?.map(|a| a.ip()).collect())
}

/// Different each time, so that no answer is remembered from before.
fn name_nobody_has() -> String {
    let now = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
    format!("huter-test-{:x}.com", now as u64)
}

fn who(address: IpAddr) -> Option<&'static str> {
    let text = address.to_string();
    let known: &[(&str, &[&str])] = &[
        ("Quad9", &["9.9.9.", "149.112.112.", "2620:fe::"]),
        (
            "Cloudflare",
            &[
                "1.1.1.",
                "1.0.0.",
                "2606:4700:4700::",
                "172.64.",
                "172.68.",
                "172.69.",
                "172.70.",
                "172.71.",
            ],
        ),
        ("Google", &["8.8.8.8", "8.8.4.4", "2001:4860:4860::", "172.217.", "172.253.", "74.125."]),
        ("AdGuard", &["94.140.14.", "94.140.15.", "2a10:50c0::"]),
        ("OpenDNS", &["208.67.222.", "208.67.220.", "2620:119:35::", "2620:119:53::"]),
        ("Mullvad", &["194.242.2.", "2a07:e340::"]),
    ];
    known.iter().find(|(_, starts)| starts.iter().any(|s| text.starts_with(s))).map(|(who, _)| *who)
}

pub(crate) struct Answer {
    pub addresses: Vec<IpAddr>,
    pub names: Vec<String>,
    pub took: Duration,
}

/// Asks one server directly. A clear "no such name" is an empty answer.
pub(crate) fn ask(
    server: IpAddr,
    name: &str,
    kind: TYPE,
    wait: Duration,
) -> Result<Answer, LookError> {
    ask_at((server, 53).into(), name, kind, wait)
}

fn ask_at(server: SocketAddr, name: &str, kind: TYPE, wait: Duration) -> Result<Answer, LookError> {
    let failed = |e: simple_dns::SimpleDnsError| LookError::Failed(e.to_string());
    let any: IpAddr = if server.is_ipv4() {
        Ipv4Addr::UNSPECIFIED.into()
    } else {
        std::net::Ipv6Addr::UNSPECIFIED.into()
    };
    let socket = UdpSocket::bind((any, 0))?;
    // Only answers from this server are let in from here on.
    socket.connect(server)?;
    let id = (time::OffsetDateTime::now_utc().unix_timestamp_nanos() >> 8) as u16;
    let mut question = Packet::new_query(id);
    question.set_flags(PacketFlag::RECURSION_DESIRED);
    let name = Name::new(name).map_err(failed)?;
    let class = QCLASS::CLASS(CLASS::IN);
    question.questions.push(Question::new(name, QTYPE::TYPE(kind), class, false));
    let start = Instant::now();
    socket.send(&question.build_bytes_vec().map_err(failed)?)?;
    let mut buffer = [0; 4096];
    loop {
        let left = wait.checked_sub(start.elapsed()).filter(|left| !left.is_zero());
        let left = left.ok_or_else(|| LookError::Failed("no answer".to_owned()))?;
        socket.set_read_timeout(Some(left))?;
        let size = socket.recv(&mut buffer)?;
        let took = start.elapsed();
        let Ok(packet) = Packet::parse(&buffer[..size]) else { continue };
        if packet.id() != id || !packet.has_flags(PacketFlag::RESPONSE) {
            continue;
        }
        if !matches!(packet.rcode(), RCODE::NoError | RCODE::NameError) {
            return Err(LookError::Failed(format!("the server refused: {:?}", packet.rcode())));
        }
        let mut answer = Answer { addresses: Vec::new(), names: Vec::new(), took };
        for record in &packet.answers {
            match &record.rdata {
                RData::A(a) => answer.addresses.push(Ipv4Addr::from(a.address).into()),
                RData::AAAA(a) => {
                    answer.addresses.push(std::net::Ipv6Addr::from(a.address).into());
                }
                RData::PTR(name) => answer.names.push(name.0.to_string()),
                _ => {}
            }
        }
        return Ok(answer);
    }
}

/// The name that belongs to an address, if it has one.
pub fn name_of(server: IpAddr, ip: IpAddr, wait: Duration) -> Result<Option<String>, LookError> {
    let backwards = match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, c, d] = ip.octets();
            format!("{d}.{c}.{b}.{a}.in-addr.arpa")
        }
        IpAddr::V6(ip) => {
            let digits: Vec<String> = ip
                .octets()
                .iter()
                .rev()
                .map(|byte| format!("{:x}.{:x}", byte & 15, byte >> 4))
                .collect();
            format!("{}.ip6.arpa", digits.join("."))
        }
    };
    let answer = ask(server, &backwards, TYPE::PTR, wait)?;
    Ok(answer.names.first().and_then(|name| crate::plain(name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use simple_dns::ResourceRecord;
    use simple_dns::rdata::A;

    /// A server on this PC that changes each question into an answer.
    fn server(answer: fn(&mut Packet<'_>)) -> SocketAddr {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        thread::spawn(move || {
            let mut buffer = [0; 1024];
            while let Ok((size, from)) = socket.recv_from(&mut buffer) {
                let mut packet = Packet::parse(&buffer[..size]).unwrap();
                packet.set_flags(PacketFlag::RESPONSE);
                socket.send_to(b"nonsense", from).unwrap();
                answer(&mut packet);
                socket.send_to(&packet.build_bytes_vec().unwrap(), from).unwrap();
            }
        });
        address
    }

    fn ask(server: SocketAddr) -> Result<Vec<IpAddr>, LookError> {
        ask_at(server, "example.com", TYPE::A, Duration::from_millis(500)).map(|a| a.addresses)
    }

    #[test]
    fn reads_answers_and_skips_nonsense() {
        let good = server(|packet| {
            let a = RData::A(A::from(Ipv4Addr::new(192, 0, 2, 1)));
            let name = Name::new_unchecked("example.com");
            packet.answers.push(ResourceRecord::new(name, CLASS::IN, 60, a));
        });
        assert_eq!(ask(good).unwrap(), [IpAddr::from([192, 0, 2, 1])]);
        let none = server(|packet| *packet.rcode_mut() = RCODE::NameError);
        assert_eq!(ask(none).unwrap(), Vec::<IpAddr>::new());
    }

    #[test]
    fn refusals_and_wrong_answers_are_not_an_answer() {
        assert!(ask(server(|packet| *packet.rcode_mut() = RCODE::Refused)).is_err());
        assert!(ask(server(|packet| packet.set_id(packet.id().wrapping_add(1)))).is_err());
    }

    #[test]
    fn blocked_needs_proof_that_the_name_exists() {
        let nowhere = Some(vec![Ipv4Addr::UNSPECIFIED.into()]);
        let somewhere = Some(vec![[192, 0, 2, 1].into()]);
        assert_eq!(blocked(None, || Some(true)), Some(true));
        assert_eq!(blocked(nowhere, || Some(true)), Some(true));
        assert_eq!(blocked(somewhere, || panic!("no need to ask")), Some(false));
        assert_eq!(blocked(None, || Some(false)), None);
        assert_eq!(blocked(None, || None), None);
        assert_eq!(any(&[None, Some(true)]), Some(true));
        assert_eq!(any(&[None, Some(false)]), None);
        assert_eq!(any(&[Some(false), Some(false)]), Some(false));
    }
}

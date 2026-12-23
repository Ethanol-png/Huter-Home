//! mDNS ("Bonjour"): devices that say what they are called and what they offer.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::time::Duration;

use simple_dns::rdata::RData;
use simple_dns::{CLASS, Name, Packet, QCLASS, QTYPE, Question, TYPE};

use super::{AllHints, Hints, ask_group};
use crate::{Home, plain};

/// "What do you offer?", then the services whose answers hold a good name.
const QUESTIONS: &[&str] = &[
    "_services._dns-sd._udp.local",
    "_airplay._tcp.local",
    "_androidtvremote2._tcp.local",
    "_companion-link._tcp.local",
    "_device-info._tcp.local",
    "_esphomelib._tcp.local",
    "_googlecast._tcp.local",
    "_hap._tcp.local",
    "_http._tcp.local",
    "_hue._tcp.local",
    "_ipp._tcp.local",
    "_matter._tcp.local",
    "_raop._tcp.local",
    "_rtsp._tcp.local",
    "_smb._tcp.local",
    "_sonos._tcp.local",
    "_spotify-connect._tcp.local",
    "_ssh._tcp.local",
    "_workstation._tcp.local",
];

pub(super) fn ask(home: &Home, wait: Duration) -> std::io::Result<AllHints> {
    let mut hints = AllHints::new();
    ask_group(home, (Ipv4Addr::new(224, 0, 0, 251), 5353), &questions(), wait, |from, answer| {
        read(home, from, answer, &mut hints);
    })?;
    Ok(hints)
}

fn questions() -> Vec<Vec<u8>> {
    QUESTIONS
        .chunks(8)
        .filter_map(|names| {
            let mut packet = Packet::new_query(0);
            for name in names {
                let class = QCLASS::CLASS(CLASS::IN);
                let kind = QTYPE::TYPE(TYPE::PTR);
                // The last flag asks for the answer to come only to this PC.
                packet.questions.push(Question::new(Name::new(name).ok()?, kind, class, true));
            }
            packet.build_bytes_vec().ok()
        })
        .collect()
}

fn read(home: &Home, from: Ipv4Addr, answer: &[u8], hints: &mut AllHints) {
    let Ok(packet) = Packet::parse(answer) else { return };
    let mut own_name = None;
    let mut good_names = Vec::new();
    let mut services = BTreeSet::new();
    let mut model = None;
    for record in packet.answers.iter().chain(&packet.additional_records) {
        let labels: Vec<String> = record.name.iter().map(ToString::to_string).collect();
        match &record.rdata {
            RData::A(a) => {
                let ip = Ipv4Addr::from(a.address);
                let name = labels.first().and_then(|name| plain(name));
                if ip == from {
                    own_name = name;
                } else if let Some(name) = name.filter(|_| home.contains(ip)) {
                    // Some devices answer for others that are asleep.
                    let names = &mut hints.entry(ip).or_default().names;
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            RData::PTR(target) => {
                let target: Vec<String> = target.0.iter().map(ToString::to_string).collect();
                let service = if labels[..].starts_with(&["_services".to_owned()]) {
                    &target
                } else {
                    &labels
                };
                if let [kind, transport, ..] = &service[..]
                    && kind.starts_with('_')
                {
                    services.insert(format!("{kind}.{transport}"));
                }
            }
            RData::TXT(txt) => {
                let kind = labels.get(1).map(String::as_str).unwrap_or_default();
                let texts = txt.attributes();
                let get = |key: &str| texts.get(key)?.as_deref().and_then(plain);
                if let Some(name) = get("fn") {
                    good_names.push(name);
                } else if matches!(kind, "_airplay" | "_ipp" | "_hap" | "_companion-link" | "_smb")
                    && let Some(name) = labels.first().and_then(|name| plain(name))
                {
                    good_names.push(name);
                }
                model = model.or_else(|| get("md")).or_else(|| get("ty")).or_else(|| get("model"));
            }
            _ => {}
        }
    }
    let Hints { names, services: known, model: known_model, .. } = hints.entry(from).or_default();
    for name in good_names.into_iter().chain(own_name) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    known.extend(services);
    *known_model = known_model.take().or(model);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::tests::home;
    use simple_dns::ResourceRecord;
    use simple_dns::rdata::{A, PTR, TXT};

    fn name(name: &str) -> Name<'_> {
        Name::new_unchecked(name)
    }

    #[test]
    fn reads_name_model_and_services() {
        let from = Ipv4Addr::from([192, 168, 1, 20]);
        let mut packet = Packet::new_reply(0);
        let record = |n, data| ResourceRecord::new(n, CLASS::IN, 120, data);
        packet.answers.push(record(
            name("_googlecast._tcp.local"),
            RData::PTR(PTR(name("abc._googlecast._tcp.local"))),
        ));
        packet.answers.push(record(
            name("_services._dns-sd._udp.local"),
            RData::PTR(PTR(name("_spotify-connect._tcp.local"))),
        ));
        let txt =
            TXT::new().with_string("fn=Kitchen display").unwrap().with_string("md=Hub").unwrap();
        packet.additional_records.push(record(name("abc._googlecast._tcp.local"), RData::TXT(txt)));
        for (host, ip) in [
            ("abc-123.local", from),
            ("asleep.local", [192, 168, 1, 21].into()),
            ("far.local", [8, 8, 8, 8].into()),
        ] {
            packet.additional_records.push(record(name(host), RData::A(A::from(ip))));
        }
        let mut hints = AllHints::new();
        read(&home([192, 168, 1, 7], 24), from, &packet.build_bytes_vec().unwrap(), &mut hints);

        let cast = &hints[&from];
        assert_eq!(cast.names, ["Kitchen display", "abc-123"]);
        assert_eq!(cast.model.as_deref(), Some("Hub"));
        assert_eq!(cast.services, ["_googlecast._tcp", "_spotify-connect._tcp"]);
        assert_eq!(hints[&Ipv4Addr::from([192, 168, 1, 21])].names, ["asleep"]);
        assert_eq!(hints.len(), 2);
    }

    #[test]
    fn nonsense_is_ignored_and_questions_fit_a_packet() {
        let mut hints = AllHints::new();
        let from = Ipv4Addr::from([192, 168, 1, 20]);
        for bad in [&b""[..], b"hello", &[0xff; 600]] {
            read(&home([192, 168, 1, 7], 24), from, bad, &mut hints);
        }
        assert!(hints.is_empty());
        let questions = questions();
        assert_eq!(questions.len(), QUESTIONS.len().div_ceil(8));
        assert!(questions.iter().all(|q| q.len() < 1200));
    }
}

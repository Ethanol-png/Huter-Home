//! SSDP, the "is anybody there?" of UPnP. Many TVs, speakers and routers answer
//! with a link to a page about themselves.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::net::Ipv4Addr;
use std::thread;
use std::time::Duration;

use super::{AllHints, Hints, ask_group};
use crate::{Home, plain};

const MAX_PAGE: u64 = 256 * 1024;
const MAX_DEVICES: usize = 64;

pub(super) fn ask(home: &Home, wait: Duration) -> std::io::Result<AllHints> {
    let question = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\n\
                    MAN: \"ssdp:discover\"\r\nMX: 1\r\nST: ssdp:all\r\n\r\n";
    let mut pages: BTreeMap<Ipv4Addr, BTreeSet<String>> = BTreeMap::new();
    let to = (Ipv4Addr::new(239, 255, 255, 250), 1900);
    ask_group(home, to, &[question.into()], wait, |from, answer| {
        if let Some(page) = page(from, answer)
            && (pages.len() < MAX_DEVICES || pages.contains_key(&from))
        {
            let known = pages.entry(from).or_default();
            if known.len() < 4 {
                known.insert(page);
            }
        }
    })?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(std::io::Error::other)?;
    Ok(thread::scope(|scope| {
        let reading: Vec<_> = pages
            .into_iter()
            .map(|(from, pages)| {
                let client = &client;
                scope.spawn(move || {
                    let mut hints = Hints::default();
                    for page in pages {
                        if let Some(text) = fetch(client, &page) {
                            read(&text, &mut hints);
                        }
                    }
                    (from, hints)
                })
            })
            .collect();
        reading.into_iter().filter_map(|page| page.join().ok()).collect()
    }))
}

/// The link in an answer. A device may only point to itself, so that nothing
/// on the network can send this PC to another address.
fn page(from: Ipv4Addr, answer: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(answer).ok()?;
    let mut lines = text.split("\r\n");
    lines.next().filter(|first| first.starts_with("HTTP/1.1 200"))?;
    let link = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("location").then(|| value.trim())
    })?;
    let url = reqwest::Url::parse(link).ok()?;
    let itself = url.scheme() == "http" && url.host_str() == Some(&from.to_string());
    itself.then(|| url.into())
}

fn fetch(client: &reqwest::blocking::Client, page: &str) -> Option<String> {
    let answer = client.get(page).send().ok()?.error_for_status().ok()?;
    let mut text = String::new();
    answer.take(MAX_PAGE).read_to_string(&mut text).ok()?;
    Some(text)
}

fn read(page: &str, hints: &mut Hints) {
    // Refuses documents with their own entities, so none can blow up.
    let Ok(xml) = roxmltree::Document::parse(page) else { return };
    let Some(device) = xml.descendants().find(|n| n.tag_name().name() == "device") else { return };
    let get = |name: &str| {
        device.children().find(|n| n.tag_name().name() == name)?.text().and_then(plain)
    };
    hints.names.extend(get("friendlyName").filter(|name| !hints.names.contains(name)));
    hints.maker = hints.maker.take().or_else(|| get("manufacturer"));
    hints.model = hints.model.take().or_else(|| get("modelName"));
    hints.services.extend(get("deviceType"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_can_only_point_to_itself() {
        let from = Ipv4Addr::from([192, 168, 1, 20]);
        let answer = |link: &str| format!("HTTP/1.1 200 OK\r\nLocation: {link}\r\n\r\n");
        let good = "http://192.168.1.20:49152/desc.xml";
        assert_eq!(page(from, answer(good).as_bytes()).as_deref(), Some(good));
        for bad in [
            "http://192.168.1.1/reboot",
            "http://192.168.1.20.example.com/",
            "http://192.168.1.20@example.com/",
            "https://192.168.1.20/",
            "file:///etc/passwd",
        ] {
            assert_eq!(page(from, answer(bad).as_bytes()), None, "{bad}");
        }
        assert_eq!(
            page(from, b"NOTIFY * HTTP/1.1\r\nLocation: http://192.168.1.20/\r\n\r\n"),
            None
        );
    }

    #[test]
    fn reads_the_page_about_a_device() {
        let mut hints = Hints::default();
        read(
            r#"<root xmlns="urn:schemas-upnp-org:device-1-0"><device>
               <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
               <friendlyName>Living room</friendlyName><manufacturer>Some Maker</manufacturer>
               <modelName>TV 55</modelName></device></root>"#,
            &mut hints,
        );
        assert_eq!(hints.names, ["Living room"]);
        assert_eq!(hints.model.as_deref(), Some("TV 55"));
        assert_eq!(hints.services.len(), 1);
        read("<!DOCTYPE a [<!ENTITY b 'c'>]><root><device/></root>", &mut hints);
        read("not xml", &mut hints);
    }
}

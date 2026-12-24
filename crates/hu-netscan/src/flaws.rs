//! Known flaws for the makers and models of devices at home, from CISA's free
//! list of flaws that attackers have used (public domain, CC0).
//!
//! The whole list is downloaded and compared here, so nothing about the devices
//! is sent anywhere. A match says that flaws are known for that maker or model,
//! not that this device has them: Hüter can't see which software it runs.

use std::io::Read;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::devices::{Device, Kind};
use crate::{LookError, Mac, plain};

const LIST: &str =
    "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";
/// Far more than the list needs, and far less than would fill the memory.
const LARGEST: u64 = 16 * 1024 * 1024;
/// How many flaws to name for one device. The rest are counted.
const NAMED: usize = 5;

/// The downloaded list.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(rename = "dateReleased", default)]
    released: String,
    vulnerabilities: Vec<Entry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Entry {
    #[serde(rename = "cveID")]
    cve_id: String,
    vendor_project: String,
    product: String,
    vulnerability_name: String,
    date_added: String,
    known_ransomware_campaign_use: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Flaw {
    /// Such as `CVE-2024-1234`.
    pub cve: String,
    pub product: String,
    pub name: String,
    /// The day CISA listed it, as `2024-05-01`.
    pub added: String,
    pub ransomware: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct DeviceFlaws {
    pub mac: Mac,
    /// The flaws name this device's model, not only its maker.
    pub same_model: bool,
    pub total: usize,
    /// The newest few.
    pub flaws: Vec<Flaw>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Notes {
    /// The day CISA put the list out, as `2024-05-01`.
    pub released: String,
    pub devices: Vec<DeviceFlaws>,
}

/// Downloads the list.
pub fn download() -> Result<Catalog, LookError> {
    download_from(LIST)
}

fn download_from(url: &str) -> Result<Catalog, LookError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("hueter")
        .build()
        .map_err(LookError::from_web)?;
    let answer =
        client.get(url).send().and_then(|a| a.error_for_status()).map_err(LookError::from_web)?;
    let mut bytes = Vec::new();
    answer.take(LARGEST + 1).read_to_end(&mut bytes).map_err(LookError::from_body)?;
    Catalog::read(&bytes)
}

impl Catalog {
    pub fn read(bytes: &[u8]) -> Result<Self, LookError> {
        if bytes.len() as u64 > LARGEST {
            return Err(LookError::BadAnswer);
        }
        let catalog: Self = serde_json::from_slice(bytes).map_err(|_| LookError::BadAnswer)?;
        if catalog.vulnerabilities.is_empty() {
            return Err(LookError::BadAnswer);
        }
        Ok(catalog)
    }

    /// The devices whose maker or model is on the list.
    pub fn notes(&self, devices: &[Device]) -> Notes {
        Notes {
            released: self.released.chars().take(10).collect(),
            devices: devices.iter().filter_map(|device| self.about(device)).collect(),
        }
    }

    fn about(&self, device: &Device) -> Option<DeviceFlaws> {
        let maker = words(device.maker.as_deref()?);
        let model = device.model.as_deref().map(compact).unwrap_or_default();
        let theirs: Vec<&Entry> = self
            .vulnerabilities
            .iter()
            .filter(|entry| same_maker(&maker, &words(&entry.vendor_project)))
            .collect();
        let exact: Vec<&Entry> = theirs
            .iter()
            .copied()
            .filter(|entry| {
                let product = compact(&entry.product);
                product.len() >= 4 && model.contains(&product)
            })
            .collect();
        let same_model = !exact.is_empty();
        // Phones and computers update themselves, and their makers have lists
        // far too long to say anything about one device.
        let by_maker = matches!(
            device.kind,
            Kind::Router
                | Kind::Storage
                | Kind::Camera
                | Kind::Printer
                | Kind::SmartHome
                | Kind::Unknown
        );
        let mut found = if same_model {
            exact
        } else if by_maker {
            theirs
        } else {
            return None;
        };
        found.sort_by(|a, b| (&b.date_added, &b.cve_id).cmp(&(&a.date_added, &a.cve_id)));
        let flaws: Vec<Flaw> = found.iter().filter_map(|entry| flaw(entry)).collect();
        (!flaws.is_empty()).then(|| DeviceFlaws {
            mac: device.mac,
            same_model,
            total: flaws.len(),
            flaws: flaws.into_iter().take(NAMED).collect(),
        })
    }
}

fn flaw(entry: &Entry) -> Option<Flaw> {
    let cve = entry.cve_id.strip_prefix("CVE-")?;
    if cve.len() > 20 || !cve.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return None;
    }
    Some(Flaw {
        cve: entry.cve_id.clone(),
        product: plain(&entry.product)?,
        name: plain(&entry.vulnerability_name)?,
        added: entry.date_added.chars().take(10).collect(),
        ransomware: entry.known_ransomware_campaign_use == "Known",
    })
}

/// The words of a name, lower case, with the few spellings in which a maker's
/// hardware address differs from its name.
fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| match word.to_lowercase().as_str() {
            "asustek" => "asus".to_owned(),
            "routerboard" => "mikrotik".to_owned(),
            other => other.to_owned(),
        })
        .collect()
}

/// Whether the vendor's words appear together in the maker's name.
fn same_maker(maker: &[String], vendor: &[String]) -> bool {
    !vendor.is_empty() && maker.windows(vendor.len()).any(|run| run == vendor)
}

fn compact(name: &str) -> String {
    words(name).concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use time::OffsetDateTime;

    fn device(maker: &str, model: Option<&str>, kind: Kind) -> Device {
        Device {
            mac: "02:00:00:00:00:01".parse().unwrap(),
            addresses: Vec::new(),
            name: None,
            own_name: None,
            model: model.map(str::to_owned),
            maker: Some(maker.to_owned()),
            kind,
            this_pc: false,
            new: false,
            online: true,
            made_up_address: false,
            first_seen: OffsetDateTime::UNIX_EPOCH,
            last_seen: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn catalog() -> Catalog {
        let entry = |cve: &str, vendor: &str, product: &str, added: &str, ransomware: &str| {
            serde_json::json!({
                "cveID": cve, "vendorProject": vendor, "product": product,
                "vulnerabilityName": format!("{vendor} {product} flaw"),
                "dateAdded": added, "knownRansomwareCampaignUse": ransomware,
            })
        };
        let list = serde_json::json!({
            "dateReleased": "2024-05-02T10:00:00.000Z",
            "vulnerabilities": [
                entry("CVE-2023-1", "TP-Link", "Archer AX21", "2023-01-01", "Unknown"),
                entry("CVE-2024-2", "TP-Link", "Multiple Routers", "2024-01-01", "Known"),
                entry("CVE-2022-3", "D-Link", "DIR-820 Router", "2022-01-01", "Unknown"),
                entry("CVE-2021-4", "Apple", "iOS", "2021-01-01", "Unknown"),
                entry("not a number", "TP-Link", "Archer", "2024-02-02", "Unknown"),
            ]
        });
        Catalog::read(list.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn a_model_on_the_list_is_told_apart_from_a_maker_on_it() {
        let by_model =
            device("TP-LINK TECHNOLOGIES CO.,LTD.", Some("Archer AX21 v3"), Kind::Router);
        let notes = catalog().notes(&[by_model]);
        assert_eq!(notes.released, "2024-05-02");
        assert!(notes.devices[0].same_model);
        assert_eq!(notes.devices[0].total, 1);
        let by_maker = device("TP-Link Systems Inc.", None, Kind::Router);
        let found = &catalog().notes(&[by_maker]).devices[0];
        assert!(!found.same_model);
        // Newest first, and the entry without a proper number is left out.
        assert_eq!(
            found.flaws.iter().map(|f| f.cve.as_str()).collect::<Vec<_>>(),
            ["CVE-2024-2", "CVE-2023-1"]
        );
        assert!(found.flaws[0].ransomware);
    }

    #[test]
    fn phones_and_other_makers_are_left_alone() {
        let phone = device("Apple, Inc.", None, Kind::Phone);
        let other = device("Linksys", None, Kind::Router);
        assert!(catalog().notes(&[phone, other]).devices.is_empty());
    }

    #[test]
    fn a_broken_or_empty_list_is_an_error() {
        assert!(Catalog::read(b"<html>").is_err());
        assert!(Catalog::read(br#"{"vulnerabilities":[]}"#).is_err());
    }

    /// A web server that answers once with exactly `answer`, then hangs up.
    fn server(answer: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/list", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            stream.write_all(answer.as_bytes()).unwrap();
        });
        url
    }

    #[test]
    fn being_offline_is_told_apart_from_a_strange_answer() {
        let of = |url: &str| download_from(url).unwrap_err();
        // Nothing listens there, as when there is no connection.
        assert_eq!(of("http://127.0.0.1:9/list"), LookError::NoConnection);
        let cut_off = "HTTP/1.1 200 OK\r\ncontent-length: 99\r\nconnection: close\r\n\r\n{";
        assert_eq!(of(&server(cut_off)), LookError::NoConnection);
        let busy = "HTTP/1.1 503 X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        assert_eq!(of(&server(busy)), LookError::BadAnswer);
        let page = "HTTP/1.1 200 OK\r\ncontent-length: 6\r\nconnection: close\r\n\r\n<html>";
        assert_eq!(of(&server(page)), LookError::BadAnswer);
    }

    /// Run in CI, where the network is open.
    #[test]
    #[ignore = "asks cisa.gov"]
    fn the_real_list_can_be_read() {
        let catalog = download().unwrap();
        assert!(catalog.vulnerabilities.len() > 1000);
    }
}

//! What adware changes to take over a browser. Everything here only reads.
//!
//! Names and addresses found on the PC are text from outside: they are shown,
//! shortened, and never acted on.

mod hosts;
mod remove;
pub mod store;

use std::path::PathBuf;
use std::sync::Arc;

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use hu_fix::Actions;
use hu_sysinfo::probe::{Read, Value};
use hu_sysinfo::{Hive, Probe, ReadError};

pub use remove::{Line, RemovePcHijacks, State, TurnOffProxy, Value as SettingValue};

/// The changes this crate can make, for the app and the service.
pub fn actions(pc: &Arc<dyn store::Store>) -> Actions {
    Actions::new().with(RemovePcHijacks(Arc::clone(pc))).with(TurnOffProxy(Arc::clone(pc)))
}

/// Who can take a setting away again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Remedy {
    /// The service, after Windows has asked.
    #[default]
    Pc,
    /// The app: the person's own proxy.
    Proxy,
    /// Only the person, or whoever set the policy.
    ByHand,
}

/// One setting that takes something over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hijack {
    pub remedy: Remedy,
    /// What it does, such as "Chrome is made to add an extension".
    pub what: String,
    /// The address, name or line that was found.
    pub value: String,
}

struct Browser {
    name: &'static str,
    policy: &'static str,
}

const CHROMIUM: &[Browser] = &[
    Browser { name: "Chrome", policy: r"SOFTWARE\Policies\Google\Chrome" },
    Browser { name: "Edge", policy: r"SOFTWARE\Policies\Microsoft\Edge" },
    Browser { name: "Brave", policy: r"SOFTWARE\Policies\BraveSoftware\Brave" },
];

/// Policy values that replace a page or a route, with what each one does.
const SETTINGS: &[(&str, &str)] = &[
    ("HomepageLocation", "has its home page set for it"),
    ("NewTabPageLocation", "has its new tab page set for it"),
    ("DefaultSearchProviderSearchURL", "has its search engine set for it"),
    ("ProxyServer", "is made to use a proxy"),
    ("ProxyPacUrl", "is made to use a proxy script"),
];

/// Policy lists, each in a key of its own.
const LISTS: &[(&str, &str)] = &[
    ("ExtensionInstallForcelist", "is made to add an extension"),
    ("RestoreOnStartupURLs", "is made to open a page when it starts"),
];

const FIREFOX: &str = r"SOFTWARE\Policies\Mozilla\Firefox";
const INTERNET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
const HIVES: [Hive; 2] = [Hive::LocalMachine, Hive::CurrentUser];

/// What was found, and why anything couldn't be read.
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub found: Vec<Hijack>,
    pub error: Option<ReadError>,
}

impl Search {
    fn add<T>(&mut self, read: Read<T>, then: impl FnOnce(&mut Vec<Hijack>, T)) {
        match read {
            Ok(value) => then(&mut self.found, value),
            Err(error) => self.error = self.error.take().or(Some(error)),
        }
    }
}

/// Looks everywhere. `hosts` is the PC's hosts file.
pub fn find(probe: &dyn Probe, hosts: &std::path::Path) -> Search {
    let mut search = Search::default();
    for hive in HIVES {
        let remedy = match hive {
            Hive::LocalMachine => Remedy::Pc,
            _ => Remedy::ByHand,
        };
        for browser in CHROMIUM {
            for (name, does) in SETTINGS {
                search.add(probe.value(hive, browser.policy, name), |found, value| {
                    push(found, remedy, browser.name, does, value.as_ref());
                });
            }
            for (list, does) in LISTS {
                let key = format!(r"{}\{list}", browser.policy);
                search.add(probe.values(hive, &key), |found, values| {
                    for value in values.into_iter().flat_map(|values| values.into_values()) {
                        push(found, remedy, browser.name, does, Some(&value));
                    }
                });
            }
        }
        let home = format!(r"{FIREFOX}\Homepage");
        search.add(probe.value(hive, &home, "URL"), |found, value| {
            push(found, remedy, "Firefox", "has its home page set for it", value.as_ref());
        });
        let extensions = format!(r"{FIREFOX}\Extensions\Install");
        search.add(probe.values(hive, &extensions), |found, values| {
            for value in values.into_iter().flat_map(|values| values.into_values()) {
                push(found, remedy, "Firefox", "is made to add an extension", Some(&value));
            }
        });
    }
    let on = probe.number(Hive::CurrentUser, INTERNET, "ProxyEnable");
    let is_on = matches!(on, Ok(Some(1)));
    search.add(on, |_, _| {});
    if is_on {
        search.add(probe.value(Hive::CurrentUser, INTERNET, "ProxyServer"), |found, value| {
            push(
                found,
                Remedy::Proxy,
                "Windows",
                "sends web traffic through a proxy",
                value.as_ref(),
            );
        });
    }
    search.add(probe.value(Hive::CurrentUser, INTERNET, "AutoConfigURL"), |found, value| {
        push(found, Remedy::Proxy, "Windows", "takes its proxy from a script", value.as_ref());
    });
    search.add(hosts::read(hosts), |found, lines| found.extend(lines));
    search
}

fn push(found: &mut Vec<Hijack>, remedy: Remedy, who: &str, does: &str, value: Option<&Value>) {
    let Some(Value::Text(text)) = value else { return };
    if text.trim().is_empty() {
        return;
    }
    let hijack = Hijack { remedy, what: format!("{who} {does}"), value: shown(text) };
    // The same setting can be there for the PC and for the user.
    if !found.iter().any(|h| h.what == hijack.what && h.value == hijack.value) {
        found.push(hijack);
    }
}

/// Text from outside, made safe to show on one line.
fn shown(text: &str) -> String {
    const MOST: usize = 200;
    let mut clean: String = text.chars().filter(|c| !c.is_control()).take(MOST).collect();
    if text.chars().count() > MOST {
        clean.push('…');
    }
    clean
}

/// The line for the overview.
pub struct HijackCheck {
    pub probe: Arc<dyn Probe>,
    /// `None` if the Windows folder isn't known.
    pub hosts: Option<PathBuf>,
}

impl Check for HijackCheck {
    fn id(&self) -> &str {
        "scan.browser-hijack"
    }

    fn module(&self) -> Module {
        Module::Scan
    }

    fn area(&self) -> Area {
        Area::Protection
    }

    fn run(&self) -> Finding {
        let search = match &self.hosts {
            Some(hosts) => find(&*self.probe, hosts),
            None => Search { found: Vec::new(), error: Some(ReadError::Unsupported) },
        };
        let new = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let finding = match (&search.found[..], &search.error) {
            ([], None) => new(Status::Good, "scan.browser-hijack.none".into()),
            ([], Some(error)) => new(Status::Unknown, "scan.browser-hijack.unknown".into())
                .with_evidence(Evidence::new("Reason", error.to_string())),
            (found, _) => {
                // The words, and with them the button, follow what can be done.
                let has = |remedy| found.iter().any(|hijack| hijack.remedy == remedy);
                let id = if has(Remedy::Pc) {
                    "scan.browser-hijack.found"
                } else if has(Remedy::Proxy) {
                    "scan.browser-hijack.proxy"
                } else {
                    "scan.browser-hijack.by-hand"
                };
                new(Status::Attention, TextRef::new(id).with("count", found.len().to_string()))
            }
        };
        let finding = search.found.iter().fold(finding, |finding, hijack| {
            finding.with_evidence(Evidence::new(hijack.what.clone(), hijack.value.clone()))
        });
        match (&search.found[..], &search.error) {
            // What was found stands, but the list may not be all of it.
            ([_, ..], Some(error)) => {
                finding.with_evidence(Evidence::new("Couldn't read everything", error.to_string()))
            }
            _ => finding,
        }
    }
}

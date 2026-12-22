//! Is the browsers' own warning about dangerous sites on?
//!
//! Only this one switch is read from the browser's settings file. Nothing else
//! in it is kept or shown.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hu_core::{Area, Check, Finding, Module, TextRef};
use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe, ReadError};

use crate::Seen;

/// Where browsers keep their settings.
#[derive(Clone, Debug)]
pub struct Browsers {
    pub local_app_data: PathBuf,
    pub roaming_app_data: PathBuf,
}

pub(crate) struct BrowserCheck {
    pub browsers: Browsers,
    pub probe: Arc<dyn Probe>,
}

impl Check for BrowserCheck {
    fn id(&self) -> &str {
        "checkup.safe-browsing"
    }

    fn module(&self) -> Module {
        Module::Protect
    }

    fn area(&self) -> Area {
        Area::Protection
    }

    fn run(&self) -> Finding {
        crate::finding(self, look(&self.browsers, &*self.probe))
    }
}

struct Chromium {
    name: &'static str,
    folder: &'static [&'static str],
    policy: &'static str,
    /// The policy's name for the switch. 0 means off.
    switch: &'static str,
    /// Edge uses SmartScreen and keeps that switch in the registry.
    registry: Option<&'static str>,
}

const CHROMIUM: &[Chromium] = &[
    Chromium {
        name: "Chrome",
        folder: &["Google", "Chrome", "User Data"],
        policy: r"SOFTWARE\Policies\Google\Chrome",
        switch: "SafeBrowsingProtectionLevel",
        registry: None,
    },
    Chromium {
        name: "Edge",
        folder: &["Microsoft", "Edge", "User Data"],
        policy: r"SOFTWARE\Policies\Microsoft\Edge",
        switch: "SmartScreenEnabled",
        registry: Some(r"Software\Microsoft\Edge\SmartScreenEnabled"),
    },
    Chromium {
        name: "Brave",
        folder: &["BraveSoftware", "Brave-Browser", "User Data"],
        policy: r"SOFTWARE\Policies\BraveSoftware\Brave",
        switch: "SafeBrowsingProtectionLevel",
        registry: None,
    },
];

fn look(browsers: &Browsers, probe: &dyn Probe) -> Read<Seen> {
    let mut found = Vec::new();
    for browser in CHROMIUM {
        let folder = browsers.local_app_data.join(browser.folder.iter().collect::<PathBuf>());
        if let Some(on) = chromium(browser, &folder, probe)? {
            found.push((browser.name, on));
        }
    }
    let firefox: PathBuf = ["Mozilla", "Firefox", "Profiles"].iter().collect();
    if let Some(on) = firefox_warns(&browsers.roaming_app_data.join(firefox))? {
        found.push(("Firefox", on));
    }

    let off: Vec<&str> = found.iter().filter(|(_, on)| !on).map(|(name, _)| *name).collect();
    let seen = if found.is_empty() {
        Seen::info("checkup.safe-browsing.no-browser")
    } else if off.is_empty() {
        Seen::good("checkup.safe-browsing.on")
    } else {
        Seen::attention(
            TextRef::new("checkup.safe-browsing.off").with("browsers", off.join(" and ")),
        )
    };
    Ok(found
        .iter()
        .fold(seen, |seen, (name, on)| seen.because(*name, if *on { "On" } else { "Off" })))
}

/// `None` if the browser isn't used here. Off in one profile counts as off.
fn chromium(browser: &Chromium, folder: &Path, probe: &dyn Probe) -> Read<Option<bool>> {
    let profiles = settings_files(folder, "Preferences")?;
    if profiles.is_empty() {
        return Ok(None);
    }
    if let Some(level) = probe.number(Hive::LocalMachine, browser.policy, browser.switch)? {
        return Ok(Some(level != 0));
    }
    if let Some(key) = browser.registry {
        return Ok(Some(probe.number(Hive::CurrentUser, key, "")? != Some(0)));
    }
    for file in profiles {
        let content = fs::read(&file).map_err(unreadable)?;
        let settings: serde_json::Value = serde_json::from_slice(&content)
            .map_err(|_| ReadError::Failed(format!("{}'s settings are damaged", browser.name)))?;
        // The browser only writes the switch once it differs from "on".
        if settings.pointer("/safebrowsing/enabled") == Some(&serde_json::Value::Bool(false)) {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

fn firefox_warns(folder: &Path) -> Read<Option<bool>> {
    const SWITCHES: [&str; 2] =
        ["browser.safebrowsing.malware.enabled", "browser.safebrowsing.phishing.enabled"];
    let profiles = settings_files(folder, "prefs.js")?;
    if profiles.is_empty() {
        return Ok(None);
    }
    for file in profiles {
        let content = fs::read(&file).map_err(unreadable)?;
        let off = String::from_utf8_lossy(&content).lines().any(|line| {
            SWITCHES.iter().any(|switch| {
                line.trim_start().starts_with(&format!("user_pref(\"{switch}\", false)"))
            })
        });
        if off {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

/// The file `name` in each folder below `folder`.
fn settings_files(folder: &Path, name: &str) -> Read<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(error)),
    };
    Ok(entries
        .flatten()
        .map(|entry| entry.path().join(name))
        .filter(|path| path.is_file())
        .collect())
}

fn unreadable(error: io::Error) -> ReadError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => ReadError::Denied,
        _ => ReadError::Failed(error.to_string()),
    }
}

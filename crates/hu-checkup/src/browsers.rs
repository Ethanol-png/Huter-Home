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
    let mut found: Vec<(&str, Read<bool>)> = Vec::new();
    for browser in CHROMIUM {
        let folder = browsers.local_app_data.join(browser.folder.iter().collect::<PathBuf>());
        let on = chromium(browser, &folder, probe).transpose();
        found.extend(on.map(|on| (browser.name, on)));
    }
    let firefox: PathBuf = ["Mozilla", "Firefox", "Profiles"].iter().collect();
    let on = firefox_warns(&browsers.roaming_app_data.join(firefox)).transpose();
    found.extend(on.map(|on| ("Firefox", on)));

    let off: Vec<&str> =
        found.iter().filter(|(_, on)| *on == Ok(false)).map(|(name, _)| *name).collect();
    let seen = if !off.is_empty() {
        Seen::attention(
            TextRef::new("checkup.safe-browsing.off").with("browsers", off.join(" and ")),
        )
    } else if let Some(error) = found.iter().find_map(|(_, on)| on.as_ref().err()) {
        return Err(error.clone());
    } else if found.is_empty() {
        Seen::info("checkup.safe-browsing.no-browser")
    } else {
        Seen::good("checkup.safe-browsing.on")
    };
    Ok(found.into_iter().fold(seen, |seen, (name, on)| {
        let state = match on {
            Ok(true) => "On".to_owned(),
            Ok(false) => "Off".to_owned(),
            Err(error) => format!("Couldn't check: {error}"),
        };
        seen.because(name, state)
    }))
}

/// Off in one profile is off, whatever the others say. If one can't be read
/// and none is off, "on" would be a guess.
fn on_everywhere(profiles: &[PathBuf], is_on: impl Fn(&Path) -> Read<bool>) -> Read<bool> {
    let seen: Vec<Read<bool>> = profiles.iter().map(|file| is_on(file)).collect();
    if seen.contains(&Ok(false)) {
        return Ok(false);
    }
    seen.into_iter().collect::<Read<Vec<bool>>>().map(|_| true)
}

/// `None` if the browser isn't used here.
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
    on_everywhere(&profiles, |file| {
        let content = fs::read(file).map_err(unreadable)?;
        let settings: serde_json::Value = serde_json::from_slice(&content)
            .map_err(|_| ReadError::Failed(format!("{}'s settings are damaged", browser.name)))?;
        // The browser only writes the switch once it differs from "on".
        Ok(settings.pointer("/safebrowsing/enabled") != Some(&serde_json::Value::Bool(false)))
    })
    .map(Some)
}

fn firefox_warns(folder: &Path) -> Read<Option<bool>> {
    const SWITCHES: [&str; 2] =
        ["browser.safebrowsing.malware.enabled", "browser.safebrowsing.phishing.enabled"];
    let profiles = settings_files(folder, "prefs.js")?;
    if profiles.is_empty() {
        return Ok(None);
    }
    on_everywhere(&profiles, |file| {
        let content = fs::read(file).map_err(unreadable)?;
        let off = String::from_utf8_lossy(&content).lines().any(|line| {
            SWITCHES.iter().any(|switch| {
                line.trim_start().starts_with(&format!("user_pref(\"{switch}\", false)"))
            })
        });
        Ok(!off)
    })
    .map(Some)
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

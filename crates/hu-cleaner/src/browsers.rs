//! Browser data, per browser, per profile and per kind of data.
//!
//! By default only crash reports are ticked, so sign-ins, saved passwords,
//! bookmarks, history and caches all survive a clean the user didn't change.
//!
//! Firefox keeps bookmarks and history in one file (`places.sqlite`), so Hüter
//! doesn't offer to clear Firefox history: Firefox can do it without the risk.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::locations::Locations;
use crate::os;
use crate::rules::{Caution, Matcher, Rule};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub enum Browser {
    Chrome,
    Edge,
    Brave,
    Firefox,
}

impl Browser {
    pub fn id(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
            Self::Brave => "brave",
            Self::Firefox => "firefox",
        }
    }
}

/// One browser profile on this PC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "BrowserProfile"))]
pub struct Profile {
    pub browser: Browser,
    /// Folder name, for example `Default` or `Profile 1`.
    pub name: String,
    /// The browser holds this file open for as long as it runs.
    #[serde(skip)]
    pub(crate) lock_file: PathBuf,
}

impl Profile {
    /// Files of a running browser can't be moved safely, so its rules wait.
    pub fn is_running(&self) -> bool {
        os::is_held_open(&self.lock_file)
    }
}

/// Files with passwords, bookmarks and settings. No rule may ever touch these,
/// whatever folder they turn up in.
pub(crate) const NEVER_TOUCH: &[&str] = &[
    // Chrome, Edge, Brave
    "Login Data",
    "Login Data For Account",
    "Web Data",
    "Bookmarks",
    "Bookmarks.bak",
    "Local State",
    "Preferences",
    "Secure Preferences",
    // Firefox
    "places.sqlite",
    "key4.db",
    "cert9.db",
    "logins.json",
    "logins-backup.json",
    "formhistory.sqlite",
    "prefs.js",
    "profiles.ini",
];

const CHROMIUM: &[(Browser, &[&str])] = &[
    (Browser::Chrome, &["Google", "Chrome", "User Data"]),
    (Browser::Edge, &["Microsoft", "Edge", "User Data"]),
    (Browser::Brave, &["BraveSoftware", "Brave-Browser", "User Data"]),
];

pub(crate) fn rules(locations: &Locations) -> Vec<Rule> {
    let mut rules = Vec::new();
    if let Some(local) = &locations.local_app_data {
        for (browser, below) in CHROMIUM {
            chromium(*browser, local, &below.iter().collect::<PathBuf>(), &mut rules);
        }
        if let Some(roaming) = &locations.roaming_app_data {
            firefox(local, roaming, &mut rules);
        }
    }
    rules
}

struct Kind {
    id: &'static str,
    below: &'static [&'static str],
    matcher: Matcher,
    pre_ticked: bool,
    caution: Option<Caution>,
}

const CHROMIUM_KINDS: &[Kind] = &[
    Kind {
        id: "browser-cache",
        below: &["Cache"],
        matcher: Matcher::Everything,
        pre_ticked: false,
        caution: Some(Caution::SlowerAtFirst),
    },
    Kind {
        id: "browser-code-cache",
        below: &["Code Cache"],
        matcher: Matcher::Everything,
        pre_ticked: false,
        caution: Some(Caution::SlowerAtFirst),
    },
    Kind {
        id: "browser-history",
        below: &[],
        matcher: Matcher::Named(&["History", "History-journal", "Visited Links"]),
        pre_ticked: false,
        caution: Some(Caution::LosesBrowsingRecord),
    },
    Kind {
        id: "browser-open-tabs",
        below: &["Sessions"],
        matcher: Matcher::Everything,
        pre_ticked: false,
        caution: Some(Caution::LosesBrowsingRecord),
    },
    Kind {
        id: "browser-cookies",
        below: &["Network"],
        matcher: Matcher::Named(&["Cookies", "Cookies-journal"]),
        pre_ticked: false,
        caution: Some(Caution::SignsYouOut),
    },
];

fn chromium(browser: Browser, local: &Path, user_data: &Path, rules: &mut Vec<Rule>) {
    let lock_file = local.join(user_data).join("lockfile");
    let profile =
        |name: &str| Profile { browser, name: name.to_owned(), lock_file: lock_file.clone() };
    let names = profiles(&local.join(user_data), |folder, name| {
        (name == "Default" || name.starts_with("Profile ")) && folder.join("Preferences").is_file()
    });
    if names.is_empty() {
        return;
    }
    rules.push(rule(
        "browser-crash-reports",
        local,
        user_data.join("Crashpad").join("reports"),
        Matcher::Pattern { start: "", endings: &[".dmp"] },
        true,
        None,
        profile("all"),
    ));
    for name in names {
        for kind in CHROMIUM_KINDS {
            let mut below = user_data.join(&name);
            below.extend(kind.below);
            rules.push(rule(
                kind.id,
                local,
                below,
                kind.matcher,
                kind.pre_ticked,
                kind.caution,
                profile(&name),
            ));
        }
    }
}

fn firefox(local: &Path, roaming: &Path, rules: &mut Vec<Rule>) {
    let folder: PathBuf = ["Mozilla", "Firefox", "Profiles"].iter().collect();
    let names = profiles(&roaming.join(&folder), |profile, _| profile.join("prefs.js").is_file());
    for name in names {
        let below = folder.join(&name);
        let profile = Profile {
            browser: Browser::Firefox,
            lock_file: roaming.join(&below).join("parent.lock"),
            name,
        };
        let mut add = |id, base: &Path, below, matcher, pre_ticked, caution| {
            rules.push(rule(id, base, below, matcher, pre_ticked, caution, profile.clone()));
        };
        add(
            "browser-crash-reports",
            roaming,
            below.join("minidumps"),
            Matcher::Pattern { start: "", endings: &[".dmp", ".extra"] },
            true,
            None,
        );
        add(
            "browser-cache",
            local,
            below.join("cache2"),
            Matcher::Everything,
            false,
            Some(Caution::SlowerAtFirst),
        );
        add(
            "browser-open-tabs",
            roaming,
            below.join("sessionstore-backups"),
            Matcher::Everything,
            false,
            Some(Caution::LosesBrowsingRecord),
        );
        add(
            "browser-cookies",
            roaming,
            below,
            Matcher::Named(&["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"]),
            false,
            Some(Caution::SignsYouOut),
        );
    }
}

fn rule(
    id: &'static str,
    base: &Path,
    below: PathBuf,
    matcher: Matcher,
    pre_ticked: bool,
    caution: Option<Caution>,
    profile: Profile,
) -> Rule {
    Rule {
        id,
        base: base.to_owned(),
        below,
        matcher,
        min_age: Duration::ZERO,
        pre_ticked,
        needs_admin: false,
        // Browsers expect their folders to exist.
        remove_empty_folders: false,
        caution,
        browser: Some(profile),
    }
}

fn profiles(folder: &Path, is_profile: impl Fn(&Path, &str) -> bool) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            is_profile(&entry.path(), &name).then_some(name)
        })
        .collect();
    names.sort();
    names
}

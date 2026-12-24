//! The extensions installed in the browsers, and what they can reach.
//!
//! Everything read here was written by others, so it is treated as hostile: see
//! the README. Nothing is changed and nothing is judged.

mod chromium;
mod files;
mod firefox;
mod text;

use std::path::PathBuf;

use serde::Serialize;

/// Where the browsers keep their profiles. `None` if Windows doesn't say.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub local_app_data: Option<PathBuf>,
    pub roaming_app_data: Option<PathBuf>,
}

/// One extension in one profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "extensions/"))]
pub struct Extension {
    pub browser: String,
    pub profile: String,
    pub id: String,
    /// `None` if it couldn't be read.
    pub name: Option<String>,
    /// `None` if the browser's files don't say clearly.
    pub on: Option<bool>,
    /// Whether it can read and change every website. `None` if that couldn't be
    /// read.
    pub every_site: Option<bool>,
}

/// A profile, or all of a browser's, that couldn't be read in full.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "extensions/"))]
pub struct Unread {
    pub browser: String,
    /// `None` if not even the list of profiles could be read.
    pub profile: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "extensions/"))]
pub struct Installed {
    pub extensions: Vec<Extension>,
    pub unread: Vec<Unread>,
    /// How many profiles were found.
    pub profiles: u32,
}

/// Everything installed, by browser, profile and name.
pub fn list(places: &Places) -> Installed {
    let mut all = Installed::default();
    chromium::list(places.local_app_data.as_deref(), &mut all);
    firefox::list(places.roaming_app_data.as_deref(), &mut all);
    all.extensions.sort_by_cached_key(|extension| {
        let name = extension.name.as_deref().unwrap_or(&extension.id).to_lowercase();
        (extension.browser.clone(), extension.profile.clone(), name)
    });
    all
}

impl Installed {
    fn not_read(&mut self, browser: &str, profile: Option<&str>) {
        let unread = Unread { browser: browser.to_owned(), profile: profile.map(str::to_owned) };
        if !self.unread.contains(&unread) {
            self.unread.push(unread);
        }
    }
}

/// Whether a pattern of a manifest means every website.
fn is_every_site(pattern: &str) -> bool {
    matches!(pattern, "<all_urls>" | "*://*/*" | "https://*/*")
}

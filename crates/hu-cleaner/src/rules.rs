//! The allow-list: every place the junk cleaner may touch.
//!
//! A rule names a well-known folder, a fixed path below it and which files
//! count. Anything no rule names can't be cleaned. Adding a rule is a
//! security-relevant change: the reviewer should be able to answer "what
//! breaks if every matching file disappears?" with "nothing".

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::locations::{Base, Locations};

const fn days(days: u64) -> Duration {
    Duration::from_secs(days * 24 * 60 * 60)
}

/// Which files below a rule's folder count as junk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// Every file, at any depth.
    Everything,
    /// Files directly in the folder with exactly one of these names.
    Named(&'static [&'static str]),
    /// Files directly in the folder with this start and one of these endings.
    Pattern { start: &'static str, endings: &'static [&'static str] },
}

impl Matcher {
    /// `below` is the file's path relative to the rule's folder.
    pub fn accepts(&self, below: &Path) -> bool {
        let mut parts = below.components();
        let (Some(first), more) = (parts.next(), parts.next().is_some()) else {
            return false;
        };
        let name = first.as_os_str();
        match self {
            Self::Everything => true,
            Self::Named(names) => !more && names.iter().any(|known| same_name(name, known)),
            Self::Pattern { start, endings } => {
                let Some(name) = name.to_str().map(str::to_ascii_lowercase) else {
                    return false;
                };
                !more
                    && name
                        .strip_prefix(start)
                        .is_some_and(|rest| endings.iter().any(|end| rest.ends_with(end)))
            }
        }
    }
}

fn same_name(name: &OsStr, known: &str) -> bool {
    name.to_str().is_some_and(|name| name.eq_ignore_ascii_case(known))
}

/// Something the user should know before ticking a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub enum Caution {
    /// Signs the user out of websites.
    SignsYouOut,
    /// The app rebuilds the files, and is slower until it has.
    SlowerAtFirst,
    /// Someone looking into a crash may want these files.
    HelpsDiagnoseCrashes,
    /// Can't be restored once closed: open tabs, history.
    LosesBrowsingRecord,
}

/// One entry in the allow-list, resolved to a folder on this PC.
#[derive(Clone, Debug)]
pub struct Rule {
    /// Stable id. The words for it live in `docs/copy` under `clean.rule.<id>`.
    pub id: &'static str,
    /// The well-known folder, trusted as it is.
    pub base: PathBuf,
    /// Fixed path below `base`. No part of it may be a link.
    pub below: PathBuf,
    pub matcher: Matcher,
    /// Files newer than this are left alone.
    pub min_age: Duration,
    /// Only low-risk rules are ticked for the user.
    pub pre_ticked: bool,
    /// Needs the Hüter service; the app on its own would be refused.
    pub needs_admin: bool,
    /// Remove folders that are empty once their files have gone.
    pub remove_empty_folders: bool,
    pub caution: Option<Caution>,
    /// Set for browser rules: which browser and profile this is.
    pub browser: Option<crate::browsers::Profile>,
}

impl Rule {
    pub fn folder(&self) -> PathBuf {
        self.base.join(&self.below)
    }

    /// Identifies the rule together with its browser profile.
    pub fn key(&self) -> String {
        match &self.browser {
            Some(profile) => format!("{}:{}:{}", self.id, profile.browser.id(), profile.name),
            None => self.id.to_owned(),
        }
    }
}

struct Template {
    id: &'static str,
    base: Base,
    below: &'static [&'static str],
    matcher: Matcher,
    min_age: Duration,
    pre_ticked: bool,
    needs_admin: bool,
    remove_empty_folders: bool,
    caution: Option<Caution>,
}

const TEMPLATES: &[Template] = &[
    // Seven days is the age Windows' own Disk Cleanup uses for temporary files.
    Template {
        id: "user-temp",
        base: Base::LocalAppData,
        below: &["Temp"],
        matcher: Matcher::Everything,
        min_age: days(7),
        pre_ticked: true,
        needs_admin: false,
        remove_empty_folders: true,
        caution: None,
    },
    Template {
        id: "windows-temp",
        base: Base::Windows,
        below: &["Temp"],
        matcher: Matcher::Everything,
        min_age: days(7),
        pre_ticked: true,
        needs_admin: true,
        remove_empty_folders: true,
        caution: None,
    },
    Template {
        id: "app-crash-dumps",
        base: Base::LocalAppData,
        below: &["CrashDumps"],
        matcher: Matcher::Pattern { start: "", endings: &[".dmp"] },
        min_age: days(1),
        pre_ticked: true,
        needs_admin: false,
        remove_empty_folders: false,
        caution: Some(Caution::HelpsDiagnoseCrashes),
    },
    Template {
        id: "error-reports",
        base: Base::LocalAppData,
        below: &["Microsoft", "Windows", "WER", "ReportArchive"],
        matcher: Matcher::Everything,
        min_age: days(1),
        pre_ticked: true,
        needs_admin: false,
        remove_empty_folders: true,
        caution: Some(Caution::HelpsDiagnoseCrashes),
    },
    Template {
        id: "error-reports-shared",
        base: Base::ProgramData,
        below: &["Microsoft", "Windows", "WER", "ReportArchive"],
        matcher: Matcher::Everything,
        min_age: days(1),
        pre_ticked: true,
        needs_admin: true,
        remove_empty_folders: true,
        caution: Some(Caution::HelpsDiagnoseCrashes),
    },
    Template {
        id: "windows-crash-dumps",
        base: Base::Windows,
        below: &["Minidump"],
        matcher: Matcher::Pattern { start: "", endings: &[".dmp"] },
        min_age: days(1),
        pre_ticked: false,
        needs_admin: true,
        remove_empty_folders: false,
        caution: Some(Caution::HelpsDiagnoseCrashes),
    },
    Template {
        id: "windows-memory-dump",
        base: Base::Windows,
        below: &[],
        matcher: Matcher::Named(&["MEMORY.DMP"]),
        min_age: days(1),
        pre_ticked: false,
        needs_admin: true,
        remove_empty_folders: false,
        caution: Some(Caution::HelpsDiagnoseCrashes),
    },
    Template {
        id: "windows-servicing-logs",
        base: Base::Windows,
        below: &["Logs", "CBS"],
        matcher: Matcher::Pattern { start: "cbspersist_", endings: &[".log", ".cab"] },
        min_age: days(30),
        pre_ticked: true,
        needs_admin: true,
        remove_empty_folders: false,
        caution: None,
    },
    Template {
        id: "thumbnails",
        base: Base::LocalAppData,
        below: &["Microsoft", "Windows", "Explorer"],
        matcher: Matcher::Pattern { start: "thumbcache_", endings: &[".db"] },
        min_age: Duration::ZERO,
        pre_ticked: false,
        needs_admin: false,
        remove_empty_folders: false,
        caution: Some(Caution::SlowerAtFirst),
    },
    Template {
        id: "graphics-cache",
        base: Base::LocalAppData,
        below: &["D3DSCache"],
        matcher: Matcher::Everything,
        min_age: days(1),
        pre_ticked: false,
        needs_admin: false,
        remove_empty_folders: true,
        caution: Some(Caution::SlowerAtFirst),
    },
];

/// Every rule that applies on this PC, browser profiles included.
pub fn all(locations: &Locations) -> Vec<Rule> {
    let mut rules: Vec<Rule> = TEMPLATES
        .iter()
        .filter_map(|template| {
            Some(Rule {
                id: template.id,
                base: locations.base(template.base)?.to_owned(),
                below: template.below.iter().collect(),
                matcher: template.matcher,
                min_age: template.min_age,
                pre_ticked: template.pre_ticked,
                needs_admin: template.needs_admin,
                remove_empty_folders: template.remove_empty_folders,
                caution: template.caution,
                browser: None,
            })
        })
        .collect();
    rules.extend(crate::browsers::rules(locations));
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_and_pattern_rules_stay_in_their_own_folder() {
        let dump = Matcher::Named(&["MEMORY.DMP"]);
        assert!(dump.accepts(Path::new("memory.dmp")));
        assert!(!dump.accepts(Path::new("System32/MEMORY.DMP")));
        assert!(!dump.accepts(Path::new("explorer.exe")));
        assert!(!dump.accepts(Path::new("")));

        let logs = Matcher::Pattern { start: "cbspersist_", endings: &[".log", ".cab"] };
        assert!(logs.accepts(Path::new("CbsPersist_20261201.cab")));
        assert!(!logs.accepts(Path::new("CBS.log")));
        assert!(!logs.accepts(Path::new("deeper/CbsPersist_1.log")));
    }

    #[test]
    fn a_pc_without_the_folders_has_no_rules() {
        assert!(all(&Locations::default()).is_empty());
    }

    #[test]
    fn rule_keys_are_unique() {
        let rules = all(&Locations::below(Path::new("/pc")));
        let mut keys: Vec<_> = rules.iter().map(Rule::key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), rules.len());
    }

    #[test]
    fn anything_that_costs_the_user_something_is_left_unticked() {
        for rule in all(&Locations::below(Path::new("/pc"))) {
            let costly = matches!(
                rule.caution,
                Some(Caution::SignsYouOut | Caution::SlowerAtFirst | Caution::LosesBrowsingRecord)
            );
            assert!(!(costly && rule.pre_ticked), "{} is pre-ticked", rule.id);
        }
    }
}

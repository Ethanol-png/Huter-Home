//! The junk clean: preview, then move what the user approved.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::guard::{CheckedFolder, Fingerprint, Guard, SkipReason};
use crate::holding::{HoldingArea, Moved, Reason, Unit};
use crate::os;
use crate::path_serde;
use crate::rules::{Caution, Matcher, Rule};
use crate::run::{Control, Progress};
use crate::walk;

/// Names an item within one preview.
pub type ItemId = u32;

/// One thing to tick: usually a file, sometimes a few that belong together.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: ItemId,
    rule: usize,
    files: Vec<(PathBuf, Fingerprint)>,
}

impl Item {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|(_, print)| print.bytes).sum()
    }

    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|(path, _)| path.as_path())
    }
}

/// Everything a clean could do. Making one changes nothing on the PC.
///
/// This stays in the program that made it. The screen gets [`Preview::groups`]
/// and [`Preview::page`], and answers with item ids, so a screen that has been
/// tampered with still can't name a file to remove.
#[derive(Debug)]
pub struct Preview {
    rules: Vec<(Rule, CheckedFolder)>,
    items: Vec<Item>,
    groups: Vec<Group>,
}

/// One rule's findings, as a card on the review screen.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "JunkGroup"))]
pub struct Group {
    /// Rule and, for browsers, profile.
    pub key: String,
    pub rule: &'static str,
    pub browser: Option<crate::browsers::Profile>,
    #[serde(serialize_with = "path_serde::display")]
    pub folder: PathBuf,
    pub items: u64,
    pub bytes: u64,
    pub pre_ticked: bool,
    pub needs_admin: bool,
    pub caution: Option<Caution>,
    /// Set when the whole group has to wait, for example for a browser.
    pub blocked: Option<SkipReason>,
    /// Folders that couldn't be read, so the numbers may be too low.
    pub unreadable_folders: u64,
}

/// One line in the file-by-file list.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "JunkLine"))]
pub struct Line {
    pub id: ItemId,
    pub paths: Vec<String>,
    pub bytes: u64,
}

/// What the user ticked in one group.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "JunkChoice"))]
pub struct Choice {
    /// [`Group::key`].
    pub group: String,
    /// The group's own box.
    pub ticked: bool,
    /// Items whose box differs from the group's.
    pub differing: BTreeSet<ItemId>,
}

impl Preview {
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Files of one group, biggest first.
    pub fn page(&self, key: &str, from: usize, count: usize) -> Vec<Line> {
        self.items_of(key)
            .skip(from)
            .take(count)
            .map(|item| Line {
                id: item.id,
                paths: item.paths().map(path_serde::readable).collect(),
                bytes: item.bytes(),
            })
            .collect()
    }

    /// Everything in one group, for its "select all" box.
    pub fn whole_group(&self, key: &str) -> BTreeSet<ItemId> {
        self.items_of(key).map(|item| item.id).collect()
    }

    /// The low-risk items that start out ticked.
    pub fn recommended(&self) -> BTreeSet<ItemId> {
        self.items
            .iter()
            .filter(|item| self.rules[item.rule].0.pre_ticked)
            .map(|item| item.id)
            .collect()
    }

    /// The items that `choices` stand for. Unknown groups and ids add nothing.
    pub fn chosen(&self, choices: &[Choice]) -> BTreeSet<ItemId> {
        choices
            .iter()
            .flat_map(|choice| {
                self.whole_group(&choice.group)
                    .into_iter()
                    .filter(|id| choice.ticked != choice.differing.contains(id))
            })
            .collect()
    }

    fn items_of(&self, key: &str) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(move |item| self.rules[item.rule].0.key() == key)
    }
}

/// Looks for junk. Reads only.
pub fn preview(rules: Vec<Rule>, guard: &Guard, control: &Control<'_>, now: SystemTime) -> Preview {
    let mut preview = Preview { rules: Vec::new(), items: Vec::new(), groups: Vec::new() };
    let mut progress = Progress::default();
    for rule in rules {
        if control.stopped() {
            break;
        }
        let mut group = Group {
            key: rule.key(),
            rule: rule.id,
            browser: rule.browser.clone(),
            folder: rule.folder(),
            items: 0,
            bytes: 0,
            pre_ticked: rule.pre_ticked,
            needs_admin: rule.needs_admin,
            caution: rule.caution,
            blocked: None,
            unreadable_folders: 0,
        };
        let folder = match guard.folder(&rule) {
            Ok(Some(folder)) => folder,
            Ok(None) => continue,
            Err(reason) => {
                group.blocked = Some(reason);
                preview.groups.push(group);
                continue;
            }
        };
        if rule.browser.as_ref().is_some_and(|browser| browser.is_running()) {
            group.blocked = Some(SkipReason::BrowserRunning);
        }

        let (found, unreadable) = junk_files(&rule, &folder, guard, control, now, &mut progress);
        group.unreadable_folders = unreadable;
        let index = preview.rules.len();
        for files in found {
            let item = Item { id: preview.items.len() as ItemId, rule: index, files };
            group.items += 1;
            group.bytes += item.bytes();
            // A blocked group shows its size but has nothing to tick.
            if group.blocked.is_none() {
                preview.items.push(item);
            }
        }
        preview.rules.push((rule, folder));
        if group.items > 0 || group.unreadable_folders > 0 {
            preview.groups.push(group);
        }
    }
    preview
}

type Files = Vec<(PathBuf, Fingerprint)>;

fn junk_files(
    rule: &Rule,
    folder: &CheckedFolder,
    guard: &Guard,
    control: &Control<'_>,
    now: SystemTime,
    progress: &mut Progress,
) -> (Vec<Files>, u64) {
    let deep = rule.matcher == Matcher::Everything;
    let mut files = Files::new();
    let unreadable = walk::files(folder.path(), control, &|_| deep, &mut |path, metadata| {
        if is_older_than(metadata, rule, now)
            && let Ok(checked) = guard.check(rule, folder, &path)
        {
            files.push((path, checked.fingerprint()));
            progress.files += 1;
            progress.bytes += metadata.len();
            control.report(*progress);
        }
    });
    files.sort_by(|a, b| b.1.bytes.cmp(&a.1.bytes).then_with(|| a.0.cmp(&b.0)));

    let units = match rule.matcher {
        // Named files are a set, such as a database and its journal.
        Matcher::Named(_) if files.is_empty() => Vec::new(),
        Matcher::Named(_) => vec![files],
        _ => files.into_iter().map(|file| vec![file]).collect(),
    };
    (units, unreadable)
}

/// Unpacking an old archive gives new files old dates, so the date a file
/// appeared on this PC counts as well.
fn is_older_than(metadata: &fs::Metadata, rule: &Rule, now: SystemTime) -> bool {
    let dates = [metadata.modified().ok(), metadata.created().ok(), changed(metadata)];
    match dates.into_iter().flatten().max() {
        Some(newest) => {
            now.duration_since(newest).map_or(rule.min_age.is_zero(), |age| age >= rule.min_age)
        }
        None => false,
    }
}

/// macOS moves the creation date back together with the modification date, so
/// there only this one, which nobody can set, tells when a file appeared.
#[cfg(unix)]
fn changed(metadata: &fs::Metadata) -> Option<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    let seconds = u64::try_from(metadata.ctime()).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(seconds))
}

#[cfg(not(unix))]
fn changed(_: &fs::Metadata) -> Option<SystemTime> {
    None
}

/// The result of [`apply`].
#[derive(Clone, Debug, Default, Serialize)]
pub struct Cleaned {
    #[serde(flatten)]
    pub moved: Moved,
    pub empty_folders_removed: u64,
}

/// Moves the chosen items to the holding area. Ids that aren't in the preview
/// are ignored; files that changed since the preview are skipped.
pub fn apply(
    preview: &Preview,
    chosen: &BTreeSet<ItemId>,
    guard: &Guard,
    holding: &HoldingArea,
    control: &Control<'_>,
    now: SystemTime,
) -> io::Result<Cleaned> {
    let items: Vec<&Item> =
        chosen.iter().filter_map(|id| preview.items.get(*id as usize)).collect();
    let units: Vec<Unit> = items
        .iter()
        .map(|item| Unit {
            rule: preview.rules[item.rule].0.key(),
            files: item.paths().map(Path::to_owned).collect(),
        })
        .collect();
    let seen: BTreeMap<&Path, Fingerprint> = items
        .iter()
        .flat_map(|item| item.files.iter().map(|(path, print)| (path.as_path(), *print)))
        .collect();

    let recheck = |unit: usize, path: &Path| {
        let (rule, folder) = &preview.rules[items[unit].rule];
        if rule.browser.as_ref().is_some_and(|browser| browser.is_running()) {
            return Err(SkipReason::BrowserRunning);
        }
        let checked = guard.check(rule, folder, path)?;
        if seen.get(path) != Some(&checked.fingerprint()) {
            return Err(SkipReason::Changed);
        }
        Ok(checked)
    };
    let moved = holding.hold(Reason::Junk, &units, &recheck, control, now)?;

    let mut empty_folders_removed = 0;
    for item in &items {
        let (rule, folder) = &preview.rules[item.rule];
        if rule.remove_empty_folders {
            for path in item.paths() {
                empty_folders_removed += remove_empty_parents(path, folder);
            }
        }
    }
    Ok(Cleaned { moved, empty_folders_removed })
}

/// Removes the folders above a cleaned file, up to the rule's own folder.
/// `remove_dir` refuses a folder that isn't empty, so nothing can be lost.
fn remove_empty_parents(path: &Path, folder: &CheckedFolder) -> u64 {
    path.ancestors()
        .skip(1)
        .take_while(|parent| *parent != folder.path() && parent.starts_with(folder.path()))
        .take_while(|parent| {
            // Removing a link would succeed even if its target has files.
            fs::symlink_metadata(parent).is_ok_and(|found| !os::is_link(&found))
                && fs::remove_dir(parent).is_ok()
        })
        .count() as u64
}

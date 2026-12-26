//! What Hüter keeps about this person, to take a copy of or to forget.
//!
//! The screen names a group by an id from the list here, never a path. Only the
//! files of that list can be copied or deleted. Everything else in Hüter's folder
//! stays, above all what is needed to get something back: quarantine, held files,
//! the undo history, encrypted drives and backups.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use time::OffsetDateTime;

use super::backup::Backups;
use super::drive::dialog;
use super::guides::Guides;
use super::watch::Watch;
use super::{network, watch};
use crate::folders;
use crate::jobs::background;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Timeline,
    Network,
    PcHistory,
    Guides,
    DeepClean,
    Scan,
    /// Which folders to back up, not the backups.
    Backups,
}

const GROUPS: [(Group, &str); 7] = [
    (Group::Timeline, "timeline"),
    (Group::Network, "network"),
    (Group::PcHistory, "pc-history"),
    (Group::Guides, "guides"),
    (Group::DeepClean, "deep-clean"),
    (Group::Scan, "scan"),
    (Group::Backups, "backups"),
];

impl Group {
    fn id(self) -> &'static str {
        GROUPS.iter().find(|(group, _)| *group == self).map_or("", |(_, id)| id)
    }
}

/// The groups with these ids. An id that isn't on the list stops everything.
fn chosen(ids: &[String]) -> Result<Vec<Group>, String> {
    let known = |id: &String| {
        let found = GROUPS.iter().find(|(_, known)| known == id);
        found.map(|(group, _)| *group).ok_or_else(|| "There is no such kind of data.".to_owned())
    };
    ids.iter().map(known).collect()
}

/// Where the files are.
struct Places {
    data: PathBuf,
    /// The note about backups. `None` if this PC has no place for it.
    record: Option<PathBuf>,
}

/// The files of a folder whose names fit, sorted. A missing folder has none.
fn matching(folder: &Path, fits: impl Fn(&str) -> bool) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(&fits) {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// The files a group may have. Not all of them have to be there.
fn files(places: &Places, group: Group) -> io::Result<Vec<PathBuf>> {
    let named = |names: &[&str]| names.iter().map(|name| places.data.join(name)).collect();
    Ok(match group {
        Group::Timeline => named(&["events.jsonl", "watch.json"]),
        Group::Network => matching(&places.data.join("network"), network::is_own_file)?,
        Group::PcHistory => named(&["drives.json", "speed-tests.json", "scores.json"]),
        Group::Guides => named(&["guides.json"]),
        Group::DeepClean => {
            matching(&places.data, |name| name.starts_with("deep-") && name.ends_with(".json"))?
        }
        Group::Scan => named(&["last-scan.json", "allowed.txt"]),
        Group::Backups => places.record.iter().cloned().collect(),
    })
}

/// The files of a group that are there.
fn present(places: &Places, group: Group) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut found = Vec::new();
    for path in files(places, group)? {
        match fs::symlink_metadata(&path) {
            // A link would lead out of Hüter's folder.
            Ok(about) if about.is_file() => found.push((path, about.len())),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

/// What a group holds now.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct OwnData {
    pub id: &'static str,
    /// `None` if that can't be read.
    pub files: Option<u32>,
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub bytes: Option<u64>,
}

/// How it went for one group.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct Outcome {
    pub id: &'static str,
    /// `None` if it all worked.
    pub error: Option<String>,
}

/// A copy that was made.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct Exported {
    /// The new folder.
    pub folder: String,
    pub outcomes: Vec<Outcome>,
}

fn list(places: &Places) -> Vec<OwnData> {
    GROUPS
        .iter()
        .map(|&(group, id)| {
            let found = present(places, group).ok();
            OwnData {
                id,
                files: found.as_ref().map(|found| u32::try_from(found.len()).unwrap_or(u32::MAX)),
                bytes: found.map(|found| found.iter().map(|(_, bytes)| bytes).sum()),
            }
        })
        .collect()
}

/// Deletes these files. One that can't be deleted is no reason to leave the
/// others, and is named.
pub(super) fn remove(paths: &[PathBuf]) -> Result<(), String> {
    let mut failed = Vec::new();
    for path in paths {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                failed.push(format!("{name}: {error}"));
            }
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("Still there: {}.", failed.join(", "))) }
}

fn forget(
    places: &Places,
    groups: &[Group],
    watch: &Watch,
    guides: &Guides,
    backups: &Backups,
) -> Vec<Outcome> {
    groups
        .iter()
        .map(|&group| {
            let done = match group {
                Group::Timeline => watch.forget(&places.data),
                Group::Network => network::forget(&places.data.join("network")),
                Group::Guides => guides.forget(),
                Group::Backups => backups.forget(),
                Group::PcHistory | Group::DeepClean | Group::Scan => files(places, group)
                    .map_err(|error| format!("Hüter can't look for them: {error}."))
                    .and_then(|paths| remove(&paths)),
            };
            Outcome { id: group.id(), error: done.err() }
        })
        .collect()
}

/// Makes a folder that wasn't there before, so that nothing gets overwritten.
fn new_folder(inside: &Path, name: &str) -> io::Result<PathBuf> {
    for number in 1..100 {
        let name = match number {
            1 => name.to_owned(),
            _ => format!("{name} ({number})"),
        };
        let folder = inside.join(name);
        match fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut from = fs::File::open(from)?;
    io::copy(&mut from, &mut fs::File::create_new(to)?)?;
    Ok(())
}

fn export(places: &Places, groups: &[Group], inside: &Path) -> Result<Exported, String> {
    let name = format!("Huter data {}", OffsetDateTime::now_utc().date());
    let folder = new_folder(inside, &name)
        .map_err(|error| format!("Hüter can't make a folder there: {error}."))?;
    let outcomes = groups
        .iter()
        .map(|&group| {
            let copied = present(places, group).and_then(|found| {
                let mut failed = Ok(());
                for (path, _) in found {
                    // The backup note may lie outside the data folder.
                    let below = path.strip_prefix(&places.data).ok();
                    let below = below.or_else(|| path.file_name().map(Path::new));
                    if let Some(below) = below
                        && let Err(error) = copy_new(&path, &folder.join(below))
                    {
                        failed = Err(error);
                    }
                }
                failed
            });
            let error = copied.err().map(|error| format!("Not all of it was copied: {error}."));
            Outcome { id: group.id(), error }
        })
        .collect();
    Ok(Exported { folder: folder.display().to_string(), outcomes })
}

fn places(backups: &Backups) -> Result<Places, String> {
    Ok(Places {
        data: folders::data().ok_or(folders::ONLY_ON_WINDOWS)?,
        record: backups.record_path().map(Path::to_path_buf),
    })
}

/// How much there is of each kind.
#[tauri::command]
pub async fn own_data_list(backups: State<'_, Backups>) -> Result<Vec<OwnData>, String> {
    let places = places(&backups)?;
    background(move || Ok(list(&places))).await
}

/// Copies the chosen kinds into a new folder, in a place the person picks.
/// Nothing if they closed the dialog.
#[tauri::command]
pub async fn own_data_export<R: Runtime>(
    window: tauri::Window<R>,
    chosen: Vec<String>,
    backups: State<'_, Backups>,
) -> Result<Option<Exported>, String> {
    let groups = self::chosen(&chosen)?;
    let places = places(&backups)?;
    let picked = dialog(&window).set_title("Pick where to put the copy").pick_folder().await;
    let Some(picked) = picked else { return Ok(None) };
    let inside = picked.path().to_path_buf();
    background(move || export(&places, &groups, &inside).map(Some)).await
}

/// Deletes the chosen kinds. It can't be undone.
#[tauri::command]
pub async fn own_data_forget<R: Runtime>(
    app: AppHandle<R>,
    chosen: Vec<String>,
) -> Result<Vec<Outcome>, String> {
    let groups = self::chosen(&chosen)?;
    let places = places(&app.state::<Backups>())?;
    background(move || {
        Ok(forget(
            &places,
            &groups,
            app.state::<watch::Watch>().inner(),
            app.state::<Guides>().inner(),
            app.state::<Backups>().inner(),
        ))
    })
    .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;

    use super::*;

    const FORGETTABLE: [&str; 18] = [
        "events.jsonl",
        "watch.json",
        "network/devices.json",
        "network/speeds.json",
        "network/apps.json",
        "network/outages.json",
        "network/known-flaws.json",
        "drives.json",
        "speed-tests.json",
        "scores.json",
        "guides.json",
        "deep-saved.json",
        "deep-report.json",
        "deep-times.json",
        "last-scan.json",
        "allowed.txt",
        "backups.json",
        "network/later.json",
    ];

    const KEPT: [&str; 12] = [
        "watch-off",
        "changes.json",
        "quarantine/1a/item.json",
        "quarantine/1a/content",
        "holding/00ff/manifest.json",
        "undo/1.json",
        "router/closed-ports.json",
        "router/fritzbox-192.168.178.1.txt",
        "vault/READ ME.txt",
        "Huter Backup/data.bin",
        "notes.json",
        "network/readme.txt",
    ];

    fn fill(folder: &Path) {
        for name in FORGETTABLE.iter().chain(&KEPT) {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("content of {name}")).unwrap();
        }
    }

    fn everything(folder: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut folders = vec![folder.to_path_buf()];
        while let Some(next) = folders.pop() {
            for entry in fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(folder).unwrap().to_string_lossy();
                    found.insert(name.replace('\\', "/"), fs::read(&path).unwrap());
                }
            }
        }
        found
    }

    fn set_up(data: &Path) -> (Places, Guides, Backups) {
        fill(data);
        let record = data.join("backups.json");
        let places = Places { data: data.to_path_buf(), record: Some(record.clone()) };
        (places, Guides::new(Some(data.join("guides.json"))), Backups::new(Some(record)))
    }

    fn all() -> Vec<Group> {
        GROUPS.iter().map(|(group, _)| *group).collect()
    }

    #[test]
    fn forgetting_everything_keeps_what_is_needed_to_get_things_back() {
        let folder = tempfile::tempdir().unwrap();
        let (places, guides, backups) = set_up(folder.path());
        let mut expected = everything(folder.path());
        expected.retain(|name, _| KEPT.contains(&name.as_str()));
        assert_eq!(expected.len(), KEPT.len());

        let outcomes = forget(&places, &all(), &Watch::default(), &guides, &backups);
        assert!(outcomes.iter().all(|outcome| outcome.error.is_none()));
        assert_eq!(everything(folder.path()), expected);
        assert!(list(&places).iter().all(|item| item.files == Some(0)));
    }

    #[test]
    fn only_the_ticked_kinds_go_and_a_failure_is_told_for_its_kind() {
        let folder = tempfile::tempdir().unwrap();
        let (places, guides, backups) = set_up(folder.path());
        // A folder in a file's place can't be deleted as a file.
        fs::remove_file(folder.path().join("drives.json")).unwrap();
        fs::create_dir(folder.path().join("drives.json")).unwrap();
        fs::write(folder.path().join("drives.json/inside"), "x").unwrap();
        let groups = [Group::PcHistory, Group::Guides];
        let outcomes = forget(&places, &groups, &Watch::default(), &guides, &backups);
        assert_eq!(outcomes[0].id, "pc-history");
        assert!(outcomes[0].error.as_ref().unwrap().contains("drives.json"));
        assert!(outcomes[1].error.is_none());
        let left = everything(folder.path());
        assert!(!left.contains_key("speed-tests.json") && !left.contains_key("guides.json"));
        assert!(left.contains_key("last-scan.json") && left.contains_key("backups.json"));
    }

    #[test]
    fn a_copy_goes_into_a_new_folder_and_overwrites_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let (places, _, _) = set_up(folder.path());
        let before = everything(folder.path());
        let target = tempfile::tempdir().unwrap();
        let first = export(&places, &all(), target.path()).unwrap();
        let second = export(&places, &all(), target.path()).unwrap();
        assert_ne!(first.folder, second.folder);
        assert!(second.folder.ends_with("(2)"));
        let mut expected = before.clone();
        expected.retain(|name, _| FORGETTABLE.contains(&name.as_str()));
        assert_eq!(everything(Path::new(&first.folder)), expected);
        assert_eq!(everything(folder.path()), before);
        assert!(first.outcomes.iter().all(|outcome| outcome.error.is_none()));
    }

    #[test]
    fn only_ids_from_the_list_are_taken() {
        assert_eq!(chosen(&["scan".to_owned()]).unwrap(), [Group::Scan]);
        for id in ["quarantine", "../undo", "C:\\", ""] {
            assert!(chosen(&["scan".to_owned(), id.to_owned()]).is_err(), "{id}");
        }
    }
}

//! The guides on the "Privacy" and "Help and guides" screens: checklists that
//! ship with the app, and which steps the person ticked.
//!
//! The words are in `docs/copy/en/guides/`. A screen names a guide and a step,
//! never an address: links are opened from the built-in file. The ticks stay in
//! a file on this PC, and say nothing about what happened to the person.

use std::{path::PathBuf, sync::Mutex};

use hu_core::{Catalog, TextRef};
use hu_sysinfo::list_file::ListFile;
use serde::{Deserialize, Serialize};
use tauri::State;

use super::drive::lock;
use crate::answer::{Answer, Problem, work};

const SOURCES: [(&str, &str); 8] = [
    ("data-brokers-au", include_str!("../../../../docs/copy/en/guides/data-brokers-au.toml")),
    ("breach", include_str!("../../../../docs/copy/en/guides/breach.toml")),
    ("hacked", include_str!("../../../../docs/copy/en/guides/hacked.toml")),
    ("accounts", include_str!("../../../../docs/copy/en/guides/accounts.toml")),
    ("password-manager", include_str!("../../../../docs/copy/en/guides/password-manager.toml")),
    ("two-factor", include_str!("../../../../docs/copy/en/guides/two-factor.toml")),
    ("ad-blocker", include_str!("../../../../docs/copy/en/guides/ad-blocker.toml")),
    ("phone-dns", include_str!("../../../../docs/copy/en/guides/phone-dns.toml")),
];
/// More than there are steps.
const MOST_TICKS: usize = 500;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Step {
    pub id: String,
    pub text: String,
    pub why: String,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub link_label: Option<String>,
    #[serde(default, skip_deserializing)]
    pub done: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Section {
    pub id: String,
    pub title: String,
    #[serde(rename(deserialize = "step", serialize = "steps"))]
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Guide {
    #[serde(default, skip_deserializing)]
    pub id: String,
    pub title: String,
    pub intro: String,
    pub checked: String,
    #[serde(rename(deserialize = "section", serialize = "sections"))]
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Tick {
    guide: String,
    step: String,
}

/// The guide with this id, as written.
pub fn guide(id: &str) -> Answer<Guide> {
    let source = SOURCES.iter().find(|(known, _)| *known == id);
    let (_, text) = source.ok_or_else(|| Problem::new("unknown", "There is no such guide."))?;
    let mut guide: Guide = toml::from_str(text)
        .map_err(|_| Problem::new("broken", "Hüter's own copy of that guide is damaged."))?;
    guide.id = id.to_owned();
    Ok(guide)
}

/// The cards of the "Learn" part, in the order they are shown.
const CARDS: [&str; 10] = [
    "score",
    "defender",
    "ransomware",
    "phishing",
    "passwords",
    "two-step",
    "updates",
    "backups",
    "public-wifi",
    "encryption",
];

#[derive(Clone, Debug, Serialize)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub means: String,
}

/// The cards, in words. Which were read is not kept.
#[tauri::command]
pub fn learn_cards(language: String) -> Answer<Vec<Card>> {
    let catalog = Catalog::load(&language)
        .map_err(|_| Problem::new("broken", "Hüter's own words are damaged."))?;
    Ok(CARDS
        .iter()
        .map(|&id| {
            let words = catalog.words(&TextRef::new(format!("learn.{id}")));
            Card { id: id.to_owned(), title: words.title, means: words.means }
        })
        .collect())
}

/// Where the ticks are kept. `None` where Hüter has no folder of its own.
pub struct Guides {
    file: Mutex<Option<PathBuf>>,
}

impl Guides {
    pub fn new(file: Option<PathBuf>) -> Self {
        Self { file: Mutex::new(file) }
    }

    /// Runs `change` on the ticks while nothing else can.
    fn ticks<T>(&self, change: impl FnOnce(&ListFile<Tick>) -> Answer<T>) -> Answer<T> {
        let file = lock(&self.file);
        let file = file
            .clone()
            .ok_or_else(|| Problem::new("no-folder", "Hüter can't keep ticks on this system."))?;
        change(&ListFile::new(file, MOST_TICKS))
    }

    /// Deletes every tick.
    pub(super) fn forget(&self) -> Result<(), String> {
        self.ticks(|file| file.clear().map_err(unwritable)).or_else(|problem| {
            // With no folder there was never anything to keep.
            if problem.code == "no-folder" { Ok(()) } else { Err(problem.text) }
        })
    }

    /// Every guide, with what was ticked. A tick for a step that is gone is
    /// ignored.
    pub fn all(&self) -> Answer<Vec<Guide>> {
        // With no folder there is nothing to tick, and the guides still show.
        let ticked = self.ticks(|file| file.read().map_err(unreadable));
        let ticked = match ticked {
            Err(problem) if problem.code != "no-folder" => return Err(problem),
            other => other.unwrap_or_default(),
        };
        SOURCES
            .iter()
            .map(|(id, _)| {
                let mut guide = guide(id)?;
                for step in guide.sections.iter_mut().flat_map(|section| &mut section.steps) {
                    step.done = ticked.iter().any(|t| t.guide == *id && t.step == step.id);
                }
                Ok(guide)
            })
            .collect()
    }

    pub fn tick(&self, id: &str, step: &str, done: bool) -> Answer<()> {
        find(id, step)?;
        let tick = Tick { guide: id.to_owned(), step: step.to_owned() };
        self.ticks(|file| {
            let mut ticks = file.read().map_err(unreadable)?;
            ticks.retain(|other| *other != tick);
            if done {
                ticks.push(tick);
            }
            file.write(&ticks).map_err(unwritable)
        })
    }

    pub fn clear(&self, id: &str) -> Answer<()> {
        guide(id)?;
        self.ticks(|file| {
            let mut ticks = file.read().map_err(unreadable)?;
            ticks.retain(|tick| tick.guide != id);
            file.write(&ticks).map_err(unwritable)
        })
    }
}

fn unreadable(error: std::io::Error) -> Problem {
    Problem::new("ticks", format!("Hüter can't read your ticks: {error}."))
}

fn unwritable(error: std::io::Error) -> Problem {
    Problem::new("ticks", format!("Hüter can't save your ticks: {error}."))
}

fn find(id: &str, step: &str) -> Answer<Step> {
    let mut steps = guide(id)?.sections.into_iter().flat_map(|section| section.steps);
    steps
        .find(|known| known.id == step)
        .ok_or_else(|| Problem::new("unknown", "That guide has no such step."))
}

#[tauri::command]
pub async fn guides(state: State<'_, Guides>) -> Answer<Vec<Guide>> {
    state.all()
}

#[tauri::command]
pub async fn guide_tick(
    guide: String,
    step: String,
    done: bool,
    state: State<'_, Guides>,
) -> Answer<()> {
    state.tick(&guide, &step, done)
}

#[tauri::command]
pub async fn guide_clear(guide: String, state: State<'_, Guides>) -> Answer<()> {
    state.clear(&guide)
}

/// Opens the step's page in the browser.
#[tauri::command]
pub async fn guide_open(guide: String, step: String) -> Answer<()> {
    let link = find(&guide, &step)?.link;
    let link = link.ok_or_else(|| Problem::new("unknown", "That step has no page."))?;
    work(move || {
        open::that_detached(link)
            .map_err(|error| Problem::new("open", format!("The page didn't open: {error}.")))
    })
    .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_guide_is_complete() {
        for (id, _) in SOURCES {
            let guide = guide(id).unwrap();
            let steps: Vec<Step> = guide.sections.into_iter().flat_map(|s| s.steps).collect();
            let ids: BTreeSet<&str> = steps.iter().map(|step| step.id.as_str()).collect();
            assert_eq!(ids.len(), steps.len(), "{id} repeats a step");
            for step in &steps {
                assert_eq!(step.link.is_some(), step.link_label.is_some(), "{}", step.id);
                assert!(step.link.as_ref().is_none_or(|link| link.starts_with("https://")));
            }
        }
    }

    #[test]
    fn hacked_makes_sense_without_links() {
        let guide = guide("hacked").unwrap();
        let order: Vec<&str> = guide.sections.iter().map(|section| section.id.as_str()).collect();
        assert_eq!(
            order,
            ["disconnect", "other-device", "secure", "sessions", "scan", "remote", "help"]
        );
        let steps: Vec<Step> = guide.sections.into_iter().flat_map(|s| s.steps).collect();
        for step in &steps {
            assert!(!step.text.is_empty() && !step.why.is_empty(), "{}", step.id);
            let words = format!("{} {}", step.text, step.why).to_lowercase();
            for pointer in ["http", "www.", "this link", "this page", "click here", "see below"] {
                assert!(!words.contains(pointer), "{} leans on a link", step.id);
            }
        }
        // The numbers to call are in the words, not only behind a link.
        let words: String = steps.into_iter().map(|step| step.text).collect();
        for number in ["1800 595 160", "1300 292 371"] {
            assert!(words.contains(number), "{number} is missing");
        }
    }

    #[test]
    fn ticks_are_kept_and_only_for_steps_that_exist() {
        let folder = tempfile::tempdir().unwrap();
        let guides = Guides::new(Some(folder.path().join("guides.json")));
        let ticked = |guides: &Guides| -> usize {
            let steps = guides.all().unwrap().into_iter().flat_map(|g| g.sections);
            steps.flat_map(|s| s.steps).filter(|step| step.done).count()
        };
        guides.tick("breach", "change", true).unwrap();
        guides.tick("breach", "change", true).unwrap();
        guides.tick("data-brokers-au", "google", true).unwrap();
        assert_eq!(ticked(&guides), 2);
        assert!(guides.tick("breach", "google", true).is_err());
        assert!(guides.tick("nothing", "change", true).is_err());
        guides.clear("breach").unwrap();
        assert_eq!(ticked(&guides), 1);
        guides.tick("data-brokers-au", "google", false).unwrap();
        assert_eq!(ticked(&guides), 0);
    }

    #[test]
    fn a_damaged_file_is_not_read_as_no_ticks() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("guides.json");
        std::fs::write(&file, b"half").unwrap();
        assert!(Guides::new(Some(file)).all().is_err());
        assert_eq!(Guides::new(None).all().unwrap().len(), SOURCES.len());
    }

    #[test]
    fn every_learn_card_has_its_words() {
        let catalog = Catalog::load("en").expect("the words load");
        for id in CARDS {
            assert!(catalog.contains(&format!("learn.{id}")), "{id}");
        }
    }
}

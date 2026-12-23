use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::{fs, mem};

use hu_netscan::connections::App;
use serde::{Deserialize, Serialize};

/// The apps that have used the network, by the path of their file.
///
/// Windows has no way to ask before a program's first connection without a
/// driver. So this notices an app soon after, and the person can block it then.
/// See ADR 5.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownApps {
    /// The apps that were there on the first look aren't news.
    looked: bool,
    /// Whether the person still has to see it.
    apps: BTreeMap<String, bool>,
}

impl KnownApps {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            // Starting again only means that known apps aren't news once more.
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, serde_json::to_vec(self)?)?;
        fs::rename(new, path)
    }

    /// Remembers these apps, and returns the ones seen for the first time.
    pub fn note(&mut self, apps: &[App]) -> Vec<String> {
        let first_look = !mem::replace(&mut self.looked, true);
        let mut new = Vec::new();
        for path in apps.iter().filter_map(|app| app.path.as_ref()) {
            if !self.apps.contains_key(path) {
                self.apps.insert(path.clone(), !first_look);
                if !first_look {
                    new.push(path.clone());
                }
            }
        }
        new
    }

    pub fn new_ones(&self) -> Vec<String> {
        self.apps.iter().filter(|(_, new)| **new).map(|(path, _)| path.clone()).collect()
    }

    pub fn accept(&mut self, path: &str) {
        if let Some(new) = self.apps.get_mut(path) {
            *new = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: Option<&str>) -> App {
        App { name: "x".to_owned(), path: path.map(str::to_owned), connections: Vec::new() }
    }

    #[test]
    fn only_apps_after_the_first_look_are_news() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("deep/apps.json");
        let mut known = KnownApps::load(&path).unwrap();
        assert!(known.note(&[app(Some("a")), app(None)]).is_empty());
        assert_eq!(known.note(&[app(Some("a")), app(Some("b"))]), ["b"]);
        assert!(known.note(&[app(Some("b"))]).is_empty(), "told twice");
        known.save(&path).unwrap();
        let mut known = KnownApps::load(&path).unwrap();
        assert_eq!(known.new_ones(), ["b"]);
        known.accept("b");
        assert!(known.new_ones().is_empty());
    }
}

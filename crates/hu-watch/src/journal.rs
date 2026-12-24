//! The events so far, one JSON line each. They stay on this PC.

use std::fs;
use std::io::{self, Write as _};
use std::path::PathBuf;

use crate::Event;

/// How many events are kept.
pub const KEPT: usize = 1000;

#[derive(Clone, Debug)]
pub struct Journal(PathBuf);

impl Journal {
    pub fn new(file: PathBuf) -> Self {
        Self(file)
    }

    /// Newest last. Lines that can't be read, such as one that a power cut
    /// left incomplete, are skipped.
    pub fn read(&self) -> io::Result<Vec<Event>> {
        match fs::read_to_string(&self.0) {
            Ok(text) => {
                Ok(text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    pub fn add(&self, events: &[Event]) -> io::Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let mut all = self.read()?;
        all.extend_from_slice(events);
        let kept = &all[all.len().saturating_sub(KEPT)..];
        let mut text = Vec::new();
        for event in kept {
            serde_json::to_writer(&mut text, event)?;
            text.push(b'\n');
        }
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = self.0.with_extension("new");
        let mut file = fs::File::create(&new)?;
        file.write_all(&text)?;
        file.sync_all()?;
        drop(file);
        fs::rename(new, &self.0)
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level;
    use time::OffsetDateTime;

    #[test]
    fn it_keeps_the_newest_and_skips_broken_lines() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("new/events.jsonl");
        let journal = Journal::new(file.clone());
        assert!(journal.read().unwrap().is_empty());
        let event = |n: usize| Event {
            at: OffsetDateTime::UNIX_EPOCH,
            about: n.to_string(),
            level: Level::Record,
            text: "watch.busy".into(),
            pop_up: false,
        };
        journal.add(&(0..KEPT).map(event).collect::<Vec<_>>()).unwrap();
        let mut text = fs::read_to_string(&file).unwrap();
        text.push_str("{\"at\":");
        fs::write(&file, text).unwrap();
        journal.add(&[event(KEPT)]).unwrap();
        let kept = journal.read().unwrap();
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept.first(), Some(&event(1)));
        assert_eq!(kept.last(), Some(&event(KEPT)));
        journal.clear().unwrap();
        journal.clear().unwrap();
        assert!(journal.read().unwrap().is_empty());
    }
}

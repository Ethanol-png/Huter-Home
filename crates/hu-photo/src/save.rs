//! Looks at the files the person picked, and writes cleaned copies beside them
//! or in a folder they chose.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{Detail, clean};

/// Bigger files are not pictures from a camera or a phone.
const MOST_BYTES: u64 = 200 * 1024 * 1024;
const MOST_FILES: usize = 500;
const ENDING: &str = " (details removed)";

/// One picture that can be cleaned.
#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub found: BTreeSet<Detail>,
    bytes: u64,
    modified: Option<SystemTime>,
}

#[derive(Debug, Default)]
pub struct Preview {
    pub items: Vec<Item>,
    /// Files that can't be cleaned, and why.
    pub refused: Vec<(PathBuf, String)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Default)]
pub struct Report {
    /// The new files.
    pub saved: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
    pub stopped: bool,
}

/// Reads each file and says what is in it. Writes nothing.
pub fn look(paths: &[PathBuf]) -> Preview {
    let mut preview = Preview::default();
    for (index, path) in paths.iter().enumerate() {
        if index >= MOST_FILES {
            let why = format!("Hüter takes {MOST_FILES} pictures at a time");
            preview.refused.push((path.clone(), why));
            continue;
        }
        let looked = open(path).and_then(|(data, modified)| {
            let found = clean(&data).map_err(io::Error::other)?.removed;
            Ok(Item { path: path.clone(), found, bytes: data.len() as u64, modified })
        });
        match looked {
            Ok(item) => preview.items.push(item),
            Err(error) => preview.refused.push((path.clone(), error.to_string())),
        }
    }
    preview
}

/// Writes a cleaned copy of each picture, next to it or into `folder`. `on` is
/// told how far it is, and answers whether to go on.
pub fn save_copies(
    preview: &Preview,
    folder: Option<&Path>,
    on: &mut dyn FnMut(Progress) -> bool,
) -> Report {
    let mut report = Report::default();
    let total = preview.items.len();
    for (done, item) in preview.items.iter().enumerate() {
        if !on(Progress { done, total }) {
            report.stopped = true;
            break;
        }
        match save(item, folder) {
            Ok(path) => report.saved.push(path),
            Err(error) => report.failed.push((item.path.clone(), error.to_string())),
        }
    }
    report
}

fn open(path: &Path) -> io::Result<(Vec<u8>, Option<SystemTime>)> {
    // Asked before opening: opening a pipe would wait for ever.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("this isn't a file"));
    }
    let file = File::open(path)?;
    let modified = file.metadata()?.modified().ok();
    let mut data = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MOST_BYTES {
        return Err(io::Error::other("the file is too big"));
    }
    Ok((data, modified))
}

fn save(item: &Item, folder: Option<&Path>) -> io::Result<PathBuf> {
    let (data, modified) = open(&item.path)?;
    if (data.len() as u64, modified) != (item.bytes, item.modified) {
        return Err(io::Error::other("it changed after you picked it"));
    }
    let cleaned = clean(&data).map_err(io::Error::other)?;
    // Cleaning the copy again must find nothing and change nothing.
    let again = clean(&cleaned.bytes).map_err(io::Error::other)?;
    if !again.removed.is_empty() || again.bytes != cleaned.bytes {
        return Err(io::Error::other("Hüter couldn't make a clean copy of it"));
    }

    let folder = folder.or_else(|| item.path.parent()).ok_or(io::ErrorKind::InvalidInput)?;
    let stem = item.path.file_stem().ok_or(io::ErrorKind::InvalidInput)?;
    let extension = item.path.extension();
    for number in 1..1000 {
        let mut name = stem.to_os_string();
        name.push(ENDING);
        if number > 1 {
            name.push(format!(" ({number})"));
        }
        if let Some(extension) = extension {
            name.push(".");
            name.push(extension);
        }
        let path = folder.join(name);
        // `create_new` fails if anything has that name, so nothing is replaced.
        let mut file = match File::create_new(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        if let Err(error) = file.write_all(&cleaned.bytes).and_then(|()| file.sync_all()) {
            drop(file);
            // Only the file made just now.
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        return Ok(path);
    }
    Err(io::Error::other("there are too many copies with that name"))
}

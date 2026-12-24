//! Reading folders and files that others may have filled.

use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The folders in `folder`, by name. Links aren't followed. `None` if `folder`
/// isn't there.
pub(crate) fn folders(folder: &Path) -> io::Result<Option<Vec<(String, PathBuf)>>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            found.push((entry.file_name().to_string_lossy().into_owned(), entry.path()));
        }
    }
    found.sort();
    Ok(Some(found))
}

/// The JSON in a file of at most `most` bytes. `None` if there is no such file.
pub(crate) fn json(file: &Path, most: u64) -> io::Result<Option<Value>> {
    let about = match fs::symlink_metadata(file) {
        Ok(about) => about,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    // A link could lead anywhere, and a pipe would never end.
    if !about.is_file() {
        return Err(io::Error::other("not an ordinary file"));
    }
    let mut content = Vec::new();
    fs::File::open(file)?.take(most + 1).read_to_end(&mut content)?;
    if content.len() as u64 > most {
        return Err(io::Error::other("too large"));
    }
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&content);
    serde_json::from_slice(content).map(Some).map_err(io::Error::other)
}

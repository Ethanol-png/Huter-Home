//! The hosts file overrides where a name leads. Ad blockers use it to block
//! sites, which is fine. Adware uses it to send well-known sites elsewhere.

use std::fs::File;
use std::io::{self, Read as _};
use std::net::IpAddr;
use std::path::Path;

use hu_sysinfo::ReadError;
use hu_sysinfo::probe::Read;

use crate::{Hijack, Remedy, shown};

/// Sites that nobody has a good reason to send to another address.
const WELL_KNOWN: &[&str] = &[
    "amazon.com",
    "apple.com",
    "bing.com",
    "facebook.com",
    "google.com",
    "live.com",
    "microsoft.com",
    "microsoftonline.com",
    "mozilla.org",
    "paypal.com",
    "windows.com",
    "windowsupdate.com",
    "youtube.com",
];

/// Where updates come from. Blocking these leaves a PC open.
const UPDATES: &[&str] = &["windowsupdate.com", "update.microsoft.com"];

/// Far more than a real hosts file needs, ad blockers included.
const MOST_BYTES: u64 = 32 * 1024 * 1024;
const MOST_FOUND: usize = 50;

pub(crate) fn read(path: &Path) -> Read<Vec<Hijack>> {
    let file = match File::open(path) {
        Ok(file) => file,
        // Without the file nothing is overridden.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(&error)),
    };
    let mut content = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut content).map_err(|error| unreadable(&error))?;
    if content.len() as u64 > MOST_BYTES {
        return Err(ReadError::Failed("the hosts file is too large to read".to_owned()));
    }
    Ok(lines(&String::from_utf8_lossy(&content)))
}

pub(crate) fn lines(content: &str) -> Vec<Hijack> {
    let mut found = Vec::new();
    for line in content.trim_start_matches('\u{feff}').lines() {
        let line = line.split('#').next().unwrap_or_default();
        let mut words = line.split_whitespace();
        let Some(Ok(address)) = words.next().map(str::parse::<IpAddr>) else { continue };
        let blocked = address.is_loopback() || address.is_unspecified();
        for name in words {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            let what = match () {
                () if blocked && is_in(&name, UPDATES) => "The hosts file blocks Windows updates",
                () if !blocked && is_in(&name, WELL_KNOWN) => {
                    "The hosts file sends a well-known site elsewhere"
                }
                () => continue,
            };
            let value = shown(&format!("{name} → {address}"));
            found.push(Hijack { remedy: Remedy::Pc, what: what.to_owned(), value });
            if found.len() == MOST_FOUND {
                return found;
            }
        }
    }
    found
}

/// Whether the name is one of these sites or a part of one.
fn is_in(name: &str, sites: &[&str]) -> bool {
    sites.iter().any(|site| {
        name.strip_suffix(site).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

fn unreadable(error: &io::Error) -> ReadError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => ReadError::Denied,
        _ => ReadError::Failed(error.to_string()),
    }
}

//! Chrome, Edge and Brave. Each profile is a folder with its settings and an
//! `Extensions/<id>/<version>` folder for each extension.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Extension, Installed, files, is_every_site};
use hu_core::plain_line;

const BROWSERS: &[(&str, &[&str])] = &[
    ("Chrome", &["Google", "Chrome", "User Data"]),
    ("Edge", &["Microsoft", "Edge", "User Data"]),
    ("Brave", &["BraveSoftware", "Brave-Browser", "User Data"]),
];

const SETTINGS_SIZE: u64 = 64 << 20;
const MANIFEST_SIZE: u64 = 1 << 20;
const WORDS_SIZE: u64 = 4 << 20;
/// More than anybody has. A profile with more is reported as not read in full.
const MOST: usize = 500;

pub(crate) fn list(local_app_data: Option<&Path>, all: &mut Installed) {
    for (browser, folder) in BROWSERS {
        let Some(base) = local_app_data else {
            all.not_read(browser, None);
            continue;
        };
        let folder = base.join(folder.iter().collect::<PathBuf>());
        match files::folders(&folder) {
            Ok(folders) => {
                for (name, folder) in folders.unwrap_or_default() {
                    profile(browser, &name, &folder, all);
                }
            }
            Err(_) => all.not_read(browser, None),
        }
    }
}

/// Whether something is there. An error if that can't be told.
fn is_there(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn profile(browser: &str, folder_name: &str, folder: &Path, all: &mut Installed) {
    let shown = plain_line(folder_name).unwrap_or_default();
    // The browser keeps other folders beside its profiles.
    let parts = ["Preferences", "Secure Preferences", "Extensions"];
    let there: io::Result<Vec<bool>> = parts.iter().map(|p| is_there(&folder.join(p))).collect();
    match there {
        Ok(there) if !there.contains(&true) => return,
        Ok(_) => {}
        Err(_) => return all.not_read(browser, Some(&shown)),
    }
    all.profiles += 1;
    let Ok(installed) = files::folders(&folder.join("Extensions")) else {
        return all.not_read(browser, Some(&shown));
    };
    // Windows keeps the switches in the "secure" file. If neither can be read,
    // the extensions are still listed, and whether they are on stays open.
    let settings: Vec<Value> = ["Secure Preferences", "Preferences"]
        .iter()
        .filter_map(|file| files::json(&folder.join(file), SETTINGS_SIZE).ok().flatten())
        .collect();
    let ids = installed.unwrap_or_default().into_iter().filter(|(id, _)| is_id(id));
    for (count, (id, folder)) in ids.enumerate() {
        if count == MOST {
            return all.not_read(browser, Some(&shown));
        }
        let version = match files::folders(&folder) {
            Ok(versions) => match newest(versions.unwrap_or_default()) {
                Some(version) => Some(version),
                // Left over from one that was removed.
                None => continue,
            },
            Err(_) => None,
        };
        let manifest = version.as_ref().and_then(|version| {
            files::json(&version.join("manifest.json"), MANIFEST_SIZE).ok().flatten()
        });
        let own =
            settings.iter().find_map(|file| file.get("extensions")?.get("settings")?.get(&id));
        let withheld =
            own.and_then(|own| own.get("withholding_permissions")) == Some(&Value::Bool(true));
        all.extensions.push(Extension {
            browser: browser.to_owned(),
            profile: shown.clone(),
            name: version.zip(manifest.as_ref()).and_then(|(v, manifest)| name(&v, manifest)),
            on: own.and_then(is_on),
            // The person may have held back what the manifest asks for.
            every_site: manifest.as_ref().map(|manifest| !withheld && reaches_every_site(manifest)),
            id,
        });
    }
}

/// An extension's id is 32 letters from a to p.
fn is_id(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The folder of the highest version, such as `2.10.0_0` over `2.9.1_0`.
fn newest(versions: Vec<(String, PathBuf)>) -> Option<PathBuf> {
    let number = |name: &str| -> Vec<u64> {
        name.split(['.', '_']).map(|part| part.parse().unwrap_or(0)).collect()
    };
    versions.into_iter().max_by_key(|(name, _)| number(name)).map(|(_, folder)| folder)
}

/// Older versions of the browser write `state`, newer ones only why it is off.
fn is_on(own: &Value) -> Option<bool> {
    let state = own.get("state").and_then(Value::as_i64);
    let no_reason = own.get("disable_reasons").and_then(|reasons| match reasons {
        Value::Array(reasons) => Some(reasons.is_empty()),
        other => other.as_i64().map(|reasons| reasons == 0),
    });
    match (state, no_reason) {
        (Some(0), _) | (_, Some(false)) => Some(false),
        (Some(1), _) | (None, Some(true)) => Some(true),
        _ => None,
    }
}

fn reaches_every_site(manifest: &Value) -> bool {
    let any = |list: Option<&Value>| {
        list.and_then(Value::as_array)
            .is_some_and(|list| list.iter().filter_map(Value::as_str).any(is_every_site))
    };
    let scripts = manifest.get("content_scripts").and_then(Value::as_array);
    any(manifest.get("permissions"))
        || any(manifest.get("host_permissions"))
        || scripts.is_some_and(|scripts| scripts.iter().any(|s| any(s.get("matches"))))
}

/// The name in the manifest. `__MSG_key__` stands for a text in the extension's
/// language files.
fn name(version: &Path, manifest: &Value) -> Option<String> {
    let name = manifest.get("name")?.as_str()?;
    let Some(key) = name.strip_prefix("__MSG_").and_then(|rest| rest.strip_suffix("__")) else {
        return plain_line(name);
    };
    // The one thing from a manifest that becomes part of a path, so only what
    // can't lead anywhere else is taken.
    let own = manifest.get("default_locale").and_then(Value::as_str).filter(|locale| {
        (1..=20).contains(&locale.len())
            && locale.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    });
    ["en", "en_US", "en_GB"].into_iter().chain(own).find_map(|locale| {
        let file = version.join("_locales").join(locale).join("messages.json");
        let words = files::json(&file, WORDS_SIZE).ok().flatten()?;
        let (_, word) = words.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?;
        plain_line(word.get("message")?.as_str()?)
    })
}

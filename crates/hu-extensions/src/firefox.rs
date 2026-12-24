//! Firefox. Each profile lists its add-ons in `extensions.json`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Extension, Installed, files, is_every_site};
use hu_core::plain_line;

const BROWSER: &str = "Firefox";
const LIST_SIZE: u64 = 16 << 20;
const MOST: usize = 500;

pub(crate) fn list(roaming_app_data: Option<&Path>, all: &mut Installed) {
    let Some(base) = roaming_app_data else { return all.not_read(BROWSER, None) };
    let folder: PathBuf = ["Mozilla", "Firefox", "Profiles"].iter().collect();
    match files::folders(&base.join(folder)) {
        Ok(folders) => {
            for (name, folder) in folders.unwrap_or_default() {
                profile(&name, &folder, all);
            }
        }
        Err(_) => all.not_read(BROWSER, None),
    }
}

fn profile(folder_name: &str, folder: &Path, all: &mut Installed) {
    let shown = plain_line(folder_name).unwrap_or_default();
    let listed = match files::json(&folder.join("extensions.json"), LIST_SIZE) {
        Ok(Some(listed)) => listed,
        // A profile that never had an add-on may have no list yet.
        Ok(None) => {
            all.profiles += u32::from(folder.join("prefs.js").is_file());
            return;
        }
        Err(_) => return all.not_read(BROWSER, Some(&shown)),
    };
    all.profiles += 1;
    let Some(addons) = listed.get("addons").and_then(Value::as_array) else {
        return all.not_read(BROWSER, Some(&shown));
    };
    let text_of = |addon: &Value, key: &str| addon.get(key)?.as_str().map(str::to_owned);
    let theirs = addons.iter().filter(|addon| {
        // Themes and languages are no extensions, and some come with Firefox.
        let built_in = text_of(addon, "location").is_some_and(|location| {
            location.starts_with("app-builtin") || location.starts_with("app-system")
        });
        text_of(addon, "type").as_deref() == Some("extension") && !built_in
    });
    for (count, addon) in theirs.enumerate() {
        if count == MOST {
            return all.not_read(BROWSER, Some(&shown));
        }
        let origins = addon.get("userPermissions").and_then(|p| p.get("origins"));
        all.extensions.push(Extension {
            browser: BROWSER.to_owned(),
            profile: shown.clone(),
            id: text_of(addon, "id").and_then(|id| plain_line(&id)).unwrap_or_default(),
            name: addon
                .get("defaultLocale")
                .and_then(|words| text_of(words, "name"))
                .and_then(|name| plain_line(&name)),
            on: addon.get("active").and_then(Value::as_bool),
            every_site: origins
                .and_then(Value::as_array)
                .map(|list| list.iter().filter_map(Value::as_str).any(is_every_site)),
        });
    }
}

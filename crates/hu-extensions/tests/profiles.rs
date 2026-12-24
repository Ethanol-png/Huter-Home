//! Made-up browser profiles.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;

use hu_extensions::{Extension, Installed, Places, Unread, list};
use serde_json::{Value, json};
use tempfile::TempDir;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccc";

struct Pc(TempDir);

impl Pc {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn json(&self, path: &str, content: &Value) {
        self.write(path, &content.to_string());
    }

    /// A version of an extension in Chrome's first profile.
    fn chrome(&self, id: &str, version: &str, manifest: &Value) {
        self.json(&format!("{PROFILE}/Extensions/{id}/{version}/manifest.json"), manifest);
    }

    fn look(&self) -> Installed {
        let folder: PathBuf = self.0.path().into();
        list(&Places {
            local_app_data: Some(folder.join("local")),
            roaming_app_data: Some(folder.join("roaming")),
        })
    }
}

const PROFILE: &str = "local/Google/Chrome/User Data/Default";
const FIREFOX: &str = "roaming/Mozilla/Firefox/Profiles/x1.default-release";

fn one<'a>(found: &'a Installed, id: &str) -> &'a Extension {
    found.extensions.iter().find(|e| e.id == id).unwrap()
}

fn unread(browser: &str, profile: &str) -> Unread {
    Unread { browser: browser.into(), profile: Some(profile.into()) }
}

#[test]
fn a_pc_without_browsers_has_nothing_and_no_trouble() {
    assert_eq!(Pc::new().look(), Installed::default());
}

#[test]
fn a_folder_windows_wont_name_is_not_read_rather_than_empty() {
    let found = list(&Places::default());
    let browsers: Vec<_> = found.unread.iter().map(|u| u.browser.as_str()).collect();
    assert_eq!(browsers, ["Chrome", "Edge", "Brave", "Firefox"]);
}

#[test]
fn chrome_names_come_from_the_newest_version_and_its_language_files() {
    let pc = Pc::new();
    pc.chrome(A, "2.9.0_0", &json!({ "name": "Old name" }));
    pc.chrome(A, "2.10.0_0", &json!({ "name": "__MSG_AppName__", "default_locale": "de" }));
    let words = json!({ "appName": { "message": "Notiz\u{202e}helfer" } });
    pc.json(&format!("{PROFILE}/Extensions/{A}/2.10.0_0/_locales/de/messages.json"), &words);
    // The extension's own language folder can't lead out of it.
    pc.chrome(B, "1_0", &json!({ "name": "__MSG_name__", "default_locale": "../../x" }));
    pc.json(
        &format!("{PROFILE}/Extensions/{B}/x/messages.json"),
        &json!({ "name": { "message": "followed" } }),
    );
    // Not an extension's folder.
    pc.json(&format!("{PROFILE}/Extensions/Temp/1/manifest.json"), &json!({ "name": "Temp" }));

    let found = pc.look();
    assert_eq!(found.profiles, 1);
    assert_eq!(found.extensions.len(), 2);
    assert_eq!(one(&found, A).name.as_deref(), Some("Notizhelfer"));
    assert_eq!(one(&found, B).name, None);
}

#[test]
fn chrome_says_on_off_or_that_it_couldnt_tell() {
    let pc = Pc::new();
    let ids = ['a', 'b', 'c', 'd', 'e', 'f'].map(|letter| letter.to_string().repeat(32));
    for id in &ids {
        pc.chrome(id, "1_0", &json!({ "name": id }));
    }
    let settings = |entries: Value| json!({ "extensions": { "settings": entries } });
    pc.json(
        &format!("{PROFILE}/Secure Preferences"),
        &settings(json!({
            (&ids[0]): { "state": 1 },
            (&ids[1]): { "state": 0 },
            (&ids[2]): { "disable_reasons": [1] },
            (&ids[3]): { "disable_reasons": [] },
            (&ids[4]): {},
        })),
    );
    pc.json(&format!("{PROFILE}/Preferences"), &settings(json!({ (&ids[5]): { "state": 1 } })));
    let found = pc.look();
    let on = ids.each_ref().map(|id| one(&found, id).on);
    assert_eq!(on, [Some(true), Some(false), Some(false), Some(true), None, Some(true)]);
}

#[test]
fn every_website_is_said_only_when_the_manifest_asks_for_it() {
    let pc = Pc::new();
    pc.chrome(A, "1_0", &json!({ "host_permissions": ["<all_urls>"] }));
    pc.chrome(B, "1_0", &json!({ "content_scripts": [{ "matches": ["*://*/*"] }] }));
    pc.chrome(
        C,
        "1_0",
        &json!({
            "permissions": ["storage", "https://example.com/*"],
            "optional_host_permissions": ["<all_urls>"],
        }),
    );
    let found = pc.look();
    assert_eq!(one(&found, A).every_site, Some(true));
    assert_eq!(one(&found, B).every_site, Some(true));
    assert_eq!(one(&found, C).every_site, Some(false));

    let held = json!({ "extensions": { "settings": { A: { "withholding_permissions": true } } } });
    pc.json(&format!("{PROFILE}/Preferences"), &held);
    assert_eq!(one(&pc.look(), A).every_site, Some(false));
}

#[test]
fn broken_oversized_and_unreadable_files_are_never_taken_for_nothing() {
    let pc = Pc::new();
    pc.write(&format!("{PROFILE}/Extensions/{A}/1_0/manifest.json"), "{ not json");
    let huge = format!(r#"{{ "name": "big", "x": "{}" }}"#, "x".repeat(1 << 20));
    pc.write(&format!("{PROFILE}/Extensions/{B}/1_0/manifest.json"), &huge);
    // A folder where the file should be can't be read, even by an administrator.
    let manifest = format!("{PROFILE}/Extensions/{C}/1_0/manifest.json/x");
    pc.write(&manifest, "");
    pc.write(&format!("{PROFILE}/Preferences"), "{ damaged");

    let found = pc.look();
    assert_eq!(found.extensions.len(), 3);
    for extension in &found.extensions {
        assert_eq!((&extension.name, extension.on, extension.every_site), (&None, None, None));
    }
}

#[test]
fn a_profile_that_cant_be_listed_is_reported() {
    let pc = Pc::new();
    // A file where the folder should be.
    pc.write(&format!("{PROFILE}/Extensions"), "");
    pc.write(&format!("{FIREFOX}/extensions.json"), "{ damaged");
    pc.write("local/Microsoft/Edge/User Data", "");
    let found = pc.look();
    assert!(found.extensions.is_empty());
    let edge = Unread { browser: "Edge".into(), profile: None };
    assert_eq!(
        found.unread,
        [unread("Chrome", "Default"), edge, unread("Firefox", "x1.default-release")]
    );
}

#[test]
fn firefox_leaves_out_what_comes_with_it() {
    let pc = Pc::new();
    let addon = |id: &str, kind: &str, location: &str| {
        json!({
            "id": id, "type": kind, "location": location, "active": true,
            "defaultLocale": { "name": id },
            "userPermissions": { "origins": ["<all_urls>"] },
        })
    };
    let mut off = addon("off@example", "extension", "app-profile");
    off["active"] = json!(false);
    off["userPermissions"] = Value::Null;
    pc.json(
        &format!("{FIREFOX}/extensions.json"),
        &json!({ "addons": [
            addon("blocker@example", "extension", "app-profile"),
            off,
            addon("theme@example", "theme", "app-profile"),
            addon("screenshots@mozilla.org", "extension", "app-builtin"),
            addon("system@mozilla.org", "extension", "app-system-defaults"),
        ] }),
    );
    let found = pc.look();
    let seen: Vec<_> =
        found.extensions.iter().map(|e| (e.id.as_str(), e.on, e.every_site)).collect();
    assert_eq!(
        seen,
        [("blocker@example", Some(true), Some(true)), ("off@example", Some(false), None)]
    );
}

#[test]
fn a_link_is_not_followed() {
    #[cfg(unix)]
    {
        let pc = Pc::new();
        pc.json("elsewhere.json", &json!({ "name": "followed" }));
        let version = pc.0.path().join(PROFILE).join("Extensions").join(A).join("1_0");
        fs::create_dir_all(&version).unwrap();
        let target: &std::path::Path = &pc.0.path().join("elsewhere.json");
        std::os::unix::fs::symlink(target, version.join("manifest.json")).unwrap();
        assert_eq!(one(&pc.look(), A).name, None);
    }
}

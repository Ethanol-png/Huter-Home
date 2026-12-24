//! Where a file is: inside a cloud service's folder or not, and on which drive.
//!
//! Windows and the services' own notes are only read.

use std::fs;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use hu_sysinfo::probe::{DriveEncryption, Hive, Probe};
use serde::Serialize;

/// A cloud folder Hüter knows. Google Drive isn't here: it documents nothing
/// that says where its folders are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub enum Cloud {
    Onedrive,
    OnedriveWork,
    Dropbox,
    DropboxWork,
}

/// A service whose folders couldn't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub enum Service {
    Onedrive,
    Dropbox,
}

/// Windows' own encryption of a drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub enum Encryption {
    On,
    Off,
    Unknown,
}

const ACCOUNTS: &str = r"Software\Microsoft\OneDrive\Accounts";
/// Dropbox's note is a few hundred bytes.
const NOTE_UP_TO: u64 = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    folders: Vec<(Cloud, PathBuf)>,
    pub unread: Vec<Service>,
}

impl Places {
    /// `app_data` holds the person's local and roaming app data folders, in
    /// either of which Dropbox writes its `info.json`.
    pub fn read(probe: &dyn Probe, app_data: &[PathBuf]) -> Self {
        let mut places = Self::default();
        places.onedrive(probe);
        places.dropbox(app_data);
        places
    }

    fn onedrive(&mut self, probe: &dyn Probe) {
        let Ok(accounts) = probe.subkeys(Hive::CurrentUser, ACCOUNTS) else {
            self.unread.push(Service::Onedrive);
            return;
        };
        for account in accounts.unwrap_or_default() {
            let cloud = if account.eq_ignore_ascii_case("Personal") {
                Cloud::Onedrive
            } else {
                Cloud::OnedriveWork
            };
            match probe.text(Hive::CurrentUser, &format!(r"{ACCOUNTS}\{account}"), "UserFolder") {
                Ok(folder) => self.add(cloud, folder.as_deref()),
                Err(_) if !self.unread.contains(&Service::Onedrive) => {
                    self.unread.push(Service::Onedrive);
                }
                Err(_) => {}
            }
        }
    }

    fn dropbox(&mut self, app_data: &[PathBuf]) {
        for base in app_data {
            let file = match fs::File::open(base.join("Dropbox").join("info.json")) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    self.unread.push(Service::Dropbox);
                    break;
                }
            };
            let mut text = String::new();
            let read = file.take(NOTE_UP_TO).read_to_string(&mut text);
            let note = read.ok().and_then(|_| {
                serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).ok()
            });
            let mut found = false;
            for (name, cloud) in [("personal", Cloud::Dropbox), ("business", Cloud::DropboxWork)] {
                let folder = note.as_ref().and_then(|note| note.get(name)?.get("path")?.as_str());
                found |= folder.is_some();
                self.add(cloud, folder);
            }
            if !found {
                self.unread.push(Service::Dropbox);
            }
            break;
        }
    }

    fn add(&mut self, cloud: Cloud, folder: Option<&str>) {
        // An empty or relative path would hold every file, or none.
        if let Some(folder) = folder.map(PathBuf::from).filter(|folder| folder.is_absolute()) {
            self.folders.push((cloud, folder));
        }
    }

    /// The cloud folder `path` is in. Of two inside each other, the inner one.
    pub fn cloud_of(&self, path: &Path) -> Option<Cloud> {
        let inside = self.folders.iter().filter(|(_, folder)| is_inside(path, folder));
        inside.max_by_key(|(_, folder)| folder.components().count()).map(|(cloud, _)| *cloud)
    }
}

/// Whole names are compared, ignoring case: `OneDrive2` isn't `OneDrive`.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let name = |part: Component<'_>| part.as_os_str().to_string_lossy().to_lowercase();
    let mut parts = path.components();
    folder.components().all(|wanted| parts.next().map(name) == Some(name(wanted)))
}

/// The letter of the drive in a path such as `C:\Users`. `None` for a network
/// path and for paths that aren't Windows' own.
pub fn drive_of(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    match text.as_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => {
            Some(char::from(letter.to_ascii_uppercase()))
        }
        _ => None,
    }
}

/// Anything in between, or that Windows doesn't say, is unknown.
pub fn encryption(probe: &dyn Probe, drive: char) -> Encryption {
    match probe.drive_encryption(drive) {
        Ok(DriveEncryption::On | DriveEncryption::Locked) => Encryption::On,
        Ok(
            DriveEncryption::Off
            | DriveEncryption::Decrypting
            | DriveEncryption::Suspended
            | DriveEncryption::WaitingForActivation,
        ) => Encryption::Off,
        Ok(DriveEncryption::Encrypting | DriveEncryption::NotEncryptable) | Err(_) => {
            Encryption::Unknown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_sysinfo::probe::ReadError;
    use hu_sysinfo::probe::fake::Fake;

    fn onedrive(folder: &Path) -> Fake {
        let key = format!(r"{ACCOUNTS}\Personal");
        Fake::default().set(Hive::CurrentUser, &key, "UserFolder", folder.to_str().unwrap())
    }

    fn dropbox_note(base: &Path, text: &str) {
        fs::create_dir_all(base.join("Dropbox")).unwrap();
        fs::write(base.join("Dropbox").join("info.json"), text).unwrap();
    }

    #[test]
    fn a_folder_that_only_starts_the_same_is_another_folder() {
        let temp = tempfile::tempdir().unwrap();
        let places = Places::read(&onedrive(&temp.path().join("OneDrive")), &[]);
        let inside = |name: &str| places.cloud_of(&temp.path().join(name).join("a.pdf"));
        assert_eq!(inside("OneDrive"), Some(Cloud::Onedrive));
        assert_eq!(inside("onedrive"), Some(Cloud::Onedrive));
        assert_eq!(inside("OneDrive2"), None);
        assert_eq!(inside("OneDriv"), None);
        assert_eq!(places.cloud_of(temp.path()), None);
    }

    #[test]
    fn dropbox_says_where_its_folders_are() {
        let temp = tempfile::tempdir().unwrap();
        let note = serde_json::json!({
            "personal": { "path": temp.path().join("Dropbox") },
            "business": { "path": temp.path().join("Dropbox").join("Team") },
        });
        dropbox_note(temp.path(), &note.to_string());
        let places = Places::read(&Fake::default(), &[temp.path().to_owned()]);
        assert_eq!(places.unread, []);
        let folder = temp.path().join("Dropbox");
        assert_eq!(places.cloud_of(&folder.join("a")), Some(Cloud::Dropbox));
        assert_eq!(places.cloud_of(&folder.join("Team").join("a")), Some(Cloud::DropboxWork));
    }

    #[test]
    fn a_damaged_dropbox_note_is_said_and_places_nothing() {
        for text in ["{\"personal\": {\"pa", "[]", "{\"personal\": {\"path\": 7}}", ""] {
            let temp = tempfile::tempdir().unwrap();
            dropbox_note(temp.path(), text);
            let places = Places::read(&Fake::default(), &[temp.path().to_owned()]);
            assert_eq!(places.unread, [Service::Dropbox], "{text}");
            assert_eq!(places.folders, []);
        }
    }

    #[test]
    fn an_empty_folder_holds_nothing_and_a_refused_registry_is_said() {
        let empty = Places::read(&onedrive(Path::new("")), &[]);
        assert_eq!(empty, Places::default());
        let denied = Fake::default().deny(Hive::CurrentUser, ACCOUNTS, ReadError::Denied);
        assert_eq!(Places::read(&denied, &[]).unread, [Service::Onedrive]);
    }

    #[test]
    fn what_windows_does_not_say_is_unknown() {
        let probe = Fake::default()
            .encrypted('C', DriveEncryption::On)
            .encrypted('D', DriveEncryption::Off)
            .encrypted('E', DriveEncryption::Encrypting);
        assert_eq!(encryption(&probe, 'C'), Encryption::On);
        assert_eq!(encryption(&probe, 'D'), Encryption::Off);
        assert_eq!(encryption(&probe, 'E'), Encryption::Unknown);
        assert_eq!(encryption(&probe, 'F'), Encryption::Unknown);
        assert_eq!(drive_of(Path::new(r"c:\Users")), Some('C'));
        assert_eq!(drive_of(Path::new(r"\\?\D:\x")), Some('D'));
        assert_eq!(drive_of(Path::new(r"\\server\share\x")), None);
    }
}

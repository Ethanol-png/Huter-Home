//! The apps Windows lists under "Installed apps".
//!
//! Apps from the Microsoft Store aren't in here. Windows removes those
//! completely by itself.

use std::path::PathBuf;

use hu_sysinfo::probe::{Hive, Probe, Read, Value};
use serde::Serialize;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "InstalledApp"))]
pub struct App {
    /// Names this entry for as long as the app is installed.
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    /// As the app told Windows. Many don't.
    pub bytes: Option<u64>,
    /// Such as `2026-05-31`.
    pub installed_on: Option<String>,
    /// Installed for every user of the PC, so removing it needs an administrator.
    pub for_everyone: bool,
    /// `false` if the app came without an uninstaller or forbids it.
    pub can_uninstall: bool,
    #[serde(skip)]
    #[cfg_attr(feature = "bindings", ts(skip))]
    pub folder: Option<PathBuf>,
    /// The command Windows would run, as the app wrote it.
    #[serde(skip)]
    #[cfg_attr(feature = "bindings", ts(skip))]
    pub uninstaller: Option<String>,
    /// Set for apps that Windows Installer looks after.
    #[serde(skip)]
    #[cfg_attr(feature = "bindings", ts(skip))]
    pub product_code: Option<String>,
}

impl App {
    /// The folder with the app's programs: the one it named, or else the one
    /// its uninstaller is in.
    pub fn home(&self) -> Option<PathBuf> {
        if self.folder.is_some() {
            return self.folder.clone();
        }
        let command = crate::uninstall::command(self, &PathBuf::new())?;
        let folder = command.program.parent()?.to_owned();
        (self.product_code.is_none() && !folder.as_os_str().is_empty()).then_some(folder)
    }
}

/// Lists the installed apps by name.
pub fn list(probe: &dyn Probe) -> Read<Vec<App>> {
    let mut apps = Vec::new();
    for (place, hive, path) in [
        ("user", Hive::CurrentUser, UNINSTALL),
        ("pc", Hive::LocalMachine, UNINSTALL),
        ("pc32", Hive::LocalMachine, UNINSTALL_32),
    ] {
        for key in probe.subkeys(hive, path)?.unwrap_or_default() {
            // One damaged entry shouldn't hide all the others.
            if let Ok(Some(app)) = read(probe, place, hive, path, &key) {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    // The same app can be listed in both the 32-bit and the 64-bit place.
    apps.dedup_by(|a, b| {
        (&a.name, &a.version, &a.uninstaller) == (&b.name, &b.version, &b.uninstaller)
    });
    Ok(apps)
}

fn read(probe: &dyn Probe, place: &str, hive: Hive, path: &str, key: &str) -> Read<Option<App>> {
    let values = probe.values(hive, &format!("{path}\\{key}"))?.unwrap_or_default();
    // Value names don't care about upper and lower case.
    let find = |name: &str| {
        values.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value)
    };
    let text = |name: &str| match find(name) {
        Some(Value::Text(text)) => {
            Some(text.trim_matches([' ', '\0'])).filter(|text| !text.is_empty()).map(str::to_owned)
        }
        _ => None,
    };
    let is_set = |name: &str| matches!(find(name), Some(Value::Number(number)) if *number != 0);
    // Windows' own list leaves these out too: parts and updates of other apps.
    let is_part = is_set("SystemComponent")
        || text("ParentKeyName").is_some()
        || text("ReleaseType").is_some_and(|kind| kind.to_lowercase().contains("update"));
    let Some(name) = text("DisplayName").filter(|_| !is_part) else {
        return Ok(None);
    };
    let product_code = (is_set("WindowsInstaller") && is_product_code(key)).then(|| key.to_owned());
    let uninstaller = text("UninstallString");
    Ok(Some(App {
        id: format!("{place}/{key}"),
        name,
        version: text("DisplayVersion"),
        publisher: text("Publisher"),
        bytes: match find("EstimatedSize") {
            Some(Value::Number(kilobytes)) => u64::try_from(*kilobytes).ok().map(|kb| kb * 1024),
            _ => None,
        },
        installed_on: text("InstallDate").as_deref().and_then(date),
        for_everyone: hive == Hive::LocalMachine,
        can_uninstall: !is_set("NoRemove") && (product_code.is_some() || uninstaller.is_some()),
        folder: text("InstallLocation")
            .map(|folder| PathBuf::from(folder.trim_matches('"').trim_end_matches('\\'))),
        uninstaller,
        product_code,
    }))
}

/// `{8-4-4-4-12}` hexadecimal digits.
pub(crate) fn is_product_code(key: &str) -> bool {
    let Some(inner) = key.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else {
        return false;
    };
    let groups: Vec<&str> = inner.split('-').collect();
    groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12])
        && groups.iter().all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Windows Installer writes `20260531`. Other forms depend on the language, so
/// they are left out rather than guessed.
fn date(text: &str) -> Option<String> {
    let is_date = text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_digit());
    let (month, day) = (text.get(4..6)?, text.get(6..8)?);
    let is_real = is_date && ("01"..="12").contains(&month) && ("01"..="31").contains(&day);
    is_real.then(|| format!("{}-{month}-{day}", &text[..4]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hu_sysinfo::probe::ReadError;
    use hu_sysinfo::probe::fake::Fake;

    const CODE: &str = "{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0}";

    fn pc() -> Fake {
        let user = format!(r"{UNINSTALL}\Paint");
        let msi = format!(r"{UNINSTALL}\{CODE}");
        let part = format!(r"{UNINSTALL}\Part");
        let update = format!(r"{UNINSTALL}\KB1");
        let (machine, me) = (Hive::LocalMachine, Hive::CurrentUser);
        Fake::default()
            .set(me, &user, "DisplayName", "Paint Shop 3.1")
            .set(me, &user, "Publisher", "Example Ltd")
            .set(me, &user, "EstimatedSize", 2048u32)
            .set(me, &user, "InstallDate", "20260531")
            .set(me, &user, "InstallLocation", r#""C:\Users\sam\AppData\Local\Paint\""#)
            .set(me, &user, "UninstallString", r"C:\Users\sam\AppData\Local\Paint\gone.exe")
            .set(machine, &msi, "DisplayName", "Archiver")
            .set(machine, &msi, "WindowsInstaller", 1u32)
            .set(machine, &msi, "InstallDate", "31.05.2026")
            .set(machine, &part, "DisplayName", "Part of Archiver")
            .set(machine, &part, "SystemComponent", 1u32)
            .set(machine, &update, "DisplayName", "Update")
            .set(machine, &update, "ReleaseType", "Security Update")
    }

    #[test]
    fn apps_are_listed_without_their_parts_and_updates() {
        let apps = list(&pc()).unwrap();
        let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Archiver", "Paint Shop 3.1"]);
        assert!(apps[0].product_code.as_ref().unwrap().eq_ignore_ascii_case(CODE));
        assert!(apps[0].for_everyone && apps[0].can_uninstall);
        assert_eq!(apps[0].installed_on, None);
        assert_eq!(apps[1].id, "user/paint");
        assert_eq!(apps[1].bytes, Some(2 << 20));
        assert_eq!(apps[1].installed_on.as_deref(), Some("2026-05-31"));
        assert_eq!(
            apps[1].folder.as_deref(),
            Some(std::path::Path::new(r"C:\Users\sam\AppData\Local\Paint"))
        );
    }

    #[test]
    fn an_app_that_forbids_it_can_not_be_removed() {
        let key = format!(r"{UNINSTALL}\Paint");
        let pc = pc().set(Hive::CurrentUser, &key, "NoRemove", 1u32);
        assert!(!list(&pc).unwrap()[1].can_uninstall);
    }

    #[test]
    fn a_list_that_can_not_be_read_is_an_error() {
        let pc = pc().deny(Hive::LocalMachine, UNINSTALL, ReadError::Denied);
        assert_eq!(list(&pc), Err(ReadError::Denied));
    }

    #[test]
    fn only_real_product_codes_count() {
        assert!(is_product_code(CODE));
        for bad in ["", "{}", "Paint", "{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0} /qn", "{0F1E}"] {
            assert!(!is_product_code(bad), "{bad}");
        }
    }
}

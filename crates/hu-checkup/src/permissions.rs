//! Which apps Windows lets use the camera, the microphone and so on, from
//! Windows' own record. It only reads.
//!
//! The record has a switch for each permission, one entry for each Store app,
//! and one for each ordinary desktop program that has used it. The desktop
//! programs share a switch of their own.

use hu_sysinfo::probe::{Read, Value};
use hu_sysinfo::{Hive, Probe};
use serde::Serialize;
use time::OffsetDateTime;

const RECORD: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";
/// The entry that holds the desktop programs.
const DESKTOP: &str = "NonPackaged";

/// A permission: our name for it, Windows' name in the record, the name of the
/// group policy that can force it, and its page in Settings.
struct Kind {
    id: &'static str,
    record: &'static str,
    policy: Option<&'static str>,
    page: &'static str,
}

macro_rules! kind {
    ($id:literal, $record:literal, $policy:expr, $page:literal) => {
        Kind {
            id: $id,
            record: $record,
            policy: $policy,
            page: concat!("ms-settings:privacy-", $page),
        }
    };
}

/// The most telling first.
const KINDS: &[Kind] = &[
    kind!("camera", "webcam", Some("LetAppsAccessCamera"), "webcam"),
    kind!("microphone", "microphone", Some("LetAppsAccessMicrophone"), "microphone"),
    kind!("location", "location", Some("LetAppsAccessLocation"), "location"),
    kind!(
        "screen-capture",
        "graphicsCaptureProgrammatic",
        Some("LetAppsAccessGraphicsCaptureProgrammatic"),
        "graphicscaptureprogrammatic"
    ),
    kind!("contacts", "contacts", Some("LetAppsAccessContacts"), "contacts"),
    kind!("calendar", "appointments", Some("LetAppsAccessCalendar"), "calendar"),
    kind!("email", "email", Some("LetAppsAccessEmail"), "email"),
    kind!("messages", "chat", Some("LetAppsAccessMessaging"), "messaging"),
    kind!("call-history", "phoneCallHistory", Some("LetAppsAccessCallHistory"), "callhistory"),
    kind!("account", "userAccountInformation", Some("LetAppsAccessAccountInfo"), "accountinfo"),
    kind!(
        "notifications",
        "userNotificationListener",
        Some("LetAppsAccessNotifications"),
        "notifications"
    ),
    kind!("documents", "documentsLibrary", None, "documents"),
    kind!("pictures", "picturesLibrary", None, "pictures"),
    kind!("videos", "videosLibrary", None, "videos"),
    kind!("downloads", "downloadsFolder", None, "downloadsfolder"),
    kind!("all-files", "broadFileSystemAccess", None, "broadfilesystemaccess"),
];

/// The page of Windows' Settings app for `permission.<id>`.
pub(crate) fn page(check_id: &str) -> Option<&'static str> {
    let id = check_id.strip_prefix("permission.")?;
    KINDS.iter().find(|kind| kind.id == id).map(|kind| kind.page)
}

/// Where the switch for a whole permission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Switch {
    On,
    Off,
    /// An organisation or a tool set a policy that turns it off.
    OffByPolicy,
    /// Off for everybody who uses this PC.
    OffForPc,
    /// Windows keeps nothing about it.
    NotSet,
    Unknown,
}

/// Whether one app may use a permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Allowed {
    Yes,
    No,
    /// Windows asks the person when the app wants it.
    Asks,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppUse {
    /// A name people may recognise.
    pub name: String,
    /// The program's path, or the package name of a Store app.
    pub id: String,
    /// True for an ordinary desktop program. These share one switch.
    pub desktop: bool,
    pub allowed: Allowed,
    /// `None` if Windows has no record of a use.
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Permission {
    pub id: &'static str,
    pub switch: Switch,
    /// Allowed first, then the most recently used.
    pub apps: Vec<AppUse>,
}

/// Every permission. One that can't be read is `Unknown`, and the others are
/// still listed.
pub fn overview(probe: &dyn Probe) -> Vec<Permission> {
    KINDS
        .iter()
        .map(|kind| {
            read(probe, kind).unwrap_or(Permission {
                id: kind.id,
                switch: Switch::Unknown,
                apps: Vec::new(),
            })
        })
        .collect()
}

/// The names of the apps that may use the permission with this id now.
pub(crate) fn allowed_apps(probe: &dyn Probe, id: &str) -> Read<Vec<String>> {
    let mut names = Vec::new();
    if let Some(kind) = KINDS.iter().find(|kind| kind.id == id) {
        let permission = read(probe, kind)?;
        if permission.switch == Switch::On {
            let allowed = permission.apps.into_iter().filter(|app| app.allowed == Allowed::Yes);
            names.extend(allowed.map(|app| app.name));
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

fn value_of(probe: &dyn Probe, hive: Hive, key: &str) -> Read<Option<String>> {
    probe.text(hive, key, "Value")
}

fn switch(probe: &dyn Probe, kind: &Kind) -> Read<Switch> {
    if let Some(name) = kind.policy
        && probe.number(Hive::LocalMachine, POLICY, name)? == Some(2)
    {
        return Ok(Switch::OffByPolicy);
    }
    let key = format!(r"{RECORD}\{}", kind.record);
    if value_of(probe, Hive::LocalMachine, &key)?.as_deref() == Some("Deny") {
        return Ok(Switch::OffForPc);
    }
    Ok(match value_of(probe, Hive::CurrentUser, &key)?.as_deref() {
        Some("Allow") => Switch::On,
        Some(_) => Switch::Off,
        None => Switch::NotSet,
    })
}

fn read(probe: &dyn Probe, kind: &Kind) -> Read<Permission> {
    let switch = switch(probe, kind)?;
    let base = format!(r"{RECORD}\{}", kind.record);
    let mut apps = Vec::new();
    for package in probe.subkeys(Hive::CurrentUser, &base)?.unwrap_or_default() {
        if package.eq_ignore_ascii_case(DESKTOP) {
            let base = format!(r"{base}\{DESKTOP}");
            let shared = allowed(value_of(probe, Hive::CurrentUser, &base)?.as_deref());
            for program in probe.subkeys(Hive::CurrentUser, &base)?.unwrap_or_default() {
                // Windows writes the path with `#` for `\`.
                let path = program.replace('#', r"\");
                let name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
                apps.push(AppUse {
                    name,
                    id: path,
                    desktop: true,
                    allowed: shared,
                    last_used: last_used(probe, &format!(r"{base}\{program}"))?,
                });
            }
        } else {
            let key = format!(r"{base}\{package}");
            apps.push(AppUse {
                name: package.split('_').next().unwrap_or(&package).to_owned(),
                desktop: false,
                allowed: allowed(value_of(probe, Hive::CurrentUser, &key)?.as_deref()),
                last_used: last_used(probe, &key)?,
                id: package,
            });
        }
    }
    apps.sort_by(|a, b| {
        let order = |app: &AppUse| (app.allowed == Allowed::No, std::cmp::Reverse(app.last_used));
        order(a).cmp(&order(b)).then_with(|| a.name.cmp(&b.name))
    });
    Ok(Permission { id: kind.id, switch, apps })
}

fn allowed(value: Option<&str>) -> Allowed {
    match value {
        Some("Allow") => Allowed::Yes,
        Some("Prompt") => Allowed::Asks,
        _ => Allowed::No,
    }
}

/// The later of the last start and the last stop.
fn last_used(probe: &dyn Probe, key: &str) -> Read<Option<OffsetDateTime>> {
    let values = probe.values(Hive::CurrentUser, key)?.unwrap_or_default();
    let ticks = |name: &str| match values.get(name) {
        Some(Value::Number(ticks)) if *ticks > 0 => Some(*ticks),
        _ => None,
    };
    let last = ticks("LastUsedTimeStart").max(ticks("LastUsedTimeStop"));
    Ok(last.and_then(from_windows))
}

/// Windows counts tenths of a microsecond since 1601.
fn from_windows(ticks: i64) -> Option<OffsetDateTime> {
    const TO_1970: i64 = 11_644_473_600;
    OffsetDateTime::from_unix_timestamp(ticks / 10_000_000 - TO_1970).ok()
}

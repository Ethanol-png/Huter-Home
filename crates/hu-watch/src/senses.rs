//! Which apps used the camera or microphone, from Windows' own record.

use hu_sysinfo::probe::Read;
use hu_sysinfo::{Hive, Probe};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub enum Sense {
    Camera,
    Microphone,
}

/// The last time an app used the camera or microphone. Windows keeps only the
/// last one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub struct Use {
    pub sense: Sense,
    /// A name people may recognise.
    pub app: String,
    /// The program's path, or the package name of a Store app.
    pub id: String,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub from: OffsetDateTime,
    /// `None` while it is still in use.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "bindings", ts(type = "string | null"))]
    pub until: Option<OffsetDateTime>,
}

const RECORD: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Ordinary programs, as opposed to Store apps, sit one level deeper.
const PROGRAMS: &str = "NonPackaged";

/// Newest first. Apps that have permission but never used it are left out.
pub fn uses(probe: &dyn Probe) -> Read<Vec<Use>> {
    let mut found = Vec::new();
    for (sense, name) in [(Sense::Camera, "webcam"), (Sense::Microphone, "microphone")] {
        let base = format!(r"{RECORD}\{name}");
        for package in probe.subkeys(Hive::CurrentUser, &base)?.unwrap_or_default() {
            if package.eq_ignore_ascii_case(PROGRAMS) {
                let base = format!(r"{base}\{PROGRAMS}");
                for program in probe.subkeys(Hive::CurrentUser, &base)?.unwrap_or_default() {
                    // Windows writes the path with `#` for `\`.
                    let path = program.replace('#', r"\");
                    let app = path.rsplit('\\').next().unwrap_or(&path).to_owned();
                    found.extend(last_use(probe, &format!(r"{base}\{program}"), sense, app, path)?);
                }
            } else {
                let app = readable_package(&package);
                found.extend(last_use(probe, &format!(r"{base}\{package}"), sense, app, package)?);
            }
        }
    }
    found.sort_by_key(|used| std::cmp::Reverse(used.from));
    Ok(found)
}

fn last_use(
    probe: &dyn Probe,
    key: &str,
    sense: Sense,
    app: String,
    id: String,
) -> Read<Option<Use>> {
    let values = probe.values(Hive::CurrentUser, key)?.unwrap_or_default();
    let time = |name: &str| match values.get(name) {
        Some(hu_sysinfo::probe::Value::Number(ticks)) if *ticks > 0 => from_windows(*ticks),
        _ => None,
    };
    let Some(from) = time("LastUsedTimeStart") else { return Ok(None) };
    Ok(Some(Use { sense, app, id, from, until: time("LastUsedTimeStop") }))
}

/// Windows counts tenths of microseconds since 1601.
fn from_windows(ticks: i64) -> Option<OffsetDateTime> {
    const TO_1970: i64 = 11_644_473_600;
    OffsetDateTime::from_unix_timestamp(ticks / 10_000_000 - TO_1970).ok()
}

/// `Microsoft.WindowsCamera_8wekyb3d8bbwe` is "WindowsCamera".
fn readable_package(package: &str) -> String {
    let name = package.split('_').next().unwrap_or(package);
    name.split_once('.').map_or(name, |(_, app)| app).to_owned()
}

//! What starts with Windows, what it costs, and switching it off and on.

pub mod change;
#[cfg(windows)]
mod tasks;

use std::path::{Path, PathBuf};

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use serde::{Deserialize, Serialize};

use crate::probe::{Hive, Probe, Read, ReadError, Value, event_data};

/// Where a startup item is registered. Together with the name it identifies
/// the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "StartupSource"))]
pub enum Source {
    UserRun,
    PcRun,
    PcRun32,
    UserFolder,
    PcFolder,
    Task,
}

impl Source {
    /// Items for every user of the PC need the Hüter service to change.
    pub fn needs_admin(self) -> bool {
        !matches!(self, Self::UserRun | Self::UserFolder)
    }

    fn hive(self) -> Hive {
        match self {
            Self::UserRun | Self::UserFolder => Hive::CurrentUser,
            Self::PcRun | Self::PcRun32 | Self::PcFolder | Self::Task => Hive::LocalMachine,
        }
    }

    fn run_key(self) -> Option<&'static str> {
        match self {
            Self::UserRun | Self::PcRun => Some(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            Self::PcRun32 => Some(r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
            _ => None,
        }
    }

    /// Where Windows (and its Task Manager) keeps the on/off switch.
    fn switch_key(self) -> Option<&'static str> {
        const APPROVED: &str =
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
        match self {
            Self::UserRun | Self::PcRun => Some(APPROVED),
            Self::PcRun32 => {
                Some(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32")
            }
            Self::UserFolder | Self::PcFolder => Some(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            ),
            Self::Task => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "StartupItem"))]
pub struct Item {
    pub source: Source,
    pub name: String,
    pub command: String,
    pub enabled: bool,
    pub needs_admin: bool,
    /// How much longer than usual it took, as measured by Windows at a recent
    /// start. `None` if Windows didn't record it as slow.
    pub slowed_by_ms: Option<u64>,
}

/// The name without what only Windows needs: `Notes.lnk` is a shortcut to "Notes".
pub fn readable_name(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((readable, "lnk" | "LNK" | "url")) if !readable.is_empty() => readable,
        _ => name,
    }
}

/// Why there are no measurements, if there aren't.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Startup {
    pub items: Vec<Item>,
    /// How long the last start took, in milliseconds.
    pub last_start_ms: Option<u64>,
    /// Set when Windows didn't let Hüter read its measurements. The screen says
    /// so instead of showing "no impact".
    pub not_measured: Option<String>,
}

/// The startup folders, for the user and for everyone.
#[derive(Clone, Debug, Default)]
pub struct Folders {
    pub user: Option<PathBuf>,
    pub pc: Option<PathBuf>,
}

/// Lists everything that starts with Windows.
pub fn list(probe: &dyn Probe, folders: &Folders) -> Read<Startup> {
    let mut items = Vec::new();
    for source in [Source::UserRun, Source::PcRun, Source::PcRun32] {
        items.extend(run_items(probe, source)?);
    }
    for (source, folder) in [(Source::UserFolder, &folders.user), (Source::PcFolder, &folders.pc)] {
        if let Some(folder) = folder {
            items.extend(folder_items(probe, source, folder)?);
        }
    }
    let (last_start_ms, not_measured) = match last_start(probe) {
        Ok(last) => (last, None),
        Err(error) => (None, Some(error.to_string())),
    };
    let mut startup = Startup { items, last_start_ms, not_measured };
    if startup.not_measured.is_none() {
        add_measurements(probe, &mut startup)?;
    }
    startup.items.sort_by(|a, b| {
        b.slowed_by_ms
            .cmp(&a.slowed_by_ms)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(startup)
}

/// The startup items of the PC this runs on, scheduled tasks included.
pub fn list_this_pc() -> Read<Startup> {
    #[cfg(windows)]
    {
        let probe = crate::probe::this_pc();
        let mut startup = list(&*probe, &tasks::startup_folders())?;
        startup.items.extend(tasks::at_sign_in()?);
        Ok(startup)
    }
    #[cfg(not(windows))]
    Err(ReadError::Unsupported)
}

fn run_items(probe: &dyn Probe, source: Source) -> Read<Vec<Item>> {
    let Some(key) = source.run_key() else {
        return Ok(Vec::new());
    };
    probe
        .values(source.hive(), key)?
        .unwrap_or_default()
        .into_iter()
        // The key's default value isn't started.
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, value)| {
            let command = match value {
                Value::Text(command) => command,
                _ => String::new(),
            };
            item(probe, source, name, command)
        })
        .collect()
}

fn folder_items(probe: &dyn Probe, source: Source, folder: &Path) -> Read<Vec<Item>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(ReadError::Denied);
        }
        Err(error) => return Err(ReadError::Failed(error.to_string())),
    };
    entries
        .flatten()
        .filter(|entry| !entry.file_name().eq_ignore_ascii_case("desktop.ini"))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            item(probe, source, name, entry.path().to_string_lossy().into_owned())
        })
        .collect()
}

fn item(probe: &dyn Probe, source: Source, name: String, command: String) -> Read<Item> {
    Ok(Item {
        enabled: is_enabled(probe, source, &name)?,
        needs_admin: source.needs_admin(),
        source,
        name,
        command,
        slowed_by_ms: None,
    })
}

/// Windows stores twelve bytes per item. An odd first byte means "off". An
/// item without an entry was never switched off.
fn is_enabled(probe: &dyn Probe, source: Source, name: &str) -> Read<bool> {
    let Some(key) = source.switch_key() else {
        return Ok(true);
    };
    Ok(match probe.value(source.hive(), key, name)? {
        Some(Value::Bytes(bytes)) => bytes.first().is_none_or(|first| first % 2 == 0),
        _ => true,
    })
}

/// Windows measures every start and notes which programs held it up.
const MEASUREMENTS: &str = "Microsoft-Windows-Diagnostics-Performance/Operational";

fn last_start(probe: &dyn Probe) -> Read<Option<u64>> {
    let events = probe.events(MEASUREMENTS, "*[System[(EventID=100)]]", 1)?;
    Ok(events.first().and_then(|event| event_data(event, "BootTime")?.parse().ok()))
}

fn add_measurements(probe: &dyn Probe, startup: &mut Startup) -> Read<()> {
    for event in probe.events(MEASUREMENTS, "*[System[(EventID=101)]]", 200)? {
        let (Some(program), Some(slower)) = (
            event_data(&event, "Name"),
            event_data(&event, "DegradationTime").and_then(|time| time.parse::<u64>().ok()),
        ) else {
            continue;
        };
        for item in &mut startup.items {
            // The newest event comes first, so the first match stays.
            if item.slowed_by_ms.is_none() && starts_program(&item.command, &program) {
                item.slowed_by_ms = Some(slower);
            }
        }
    }
    Ok(())
}

/// Whether a command line starts `program`, such as `OneDrive.exe`.
fn starts_program(command: &str, program: &str) -> bool {
    let command = command.trim().to_lowercase();
    let program = program.to_lowercase();
    let path = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        // Without quotes the path may hold spaces, so it ends after ".exe".
        None => command.find(".exe").map_or(command.as_str(), |at| &command[..at + 4]),
    };
    !program.is_empty() && path.rsplit(['\\', '/']).next() == Some(&program)
}

/// How long starting Windows takes and how many programs start with it.
pub struct StartupCheck<F>(pub F);

impl<F: Fn() -> Read<Startup> + Send + Sync> Check for StartupCheck<F> {
    fn id(&self) -> &str {
        "clean.startup"
    }

    fn module(&self) -> Module {
        Module::Clean
    }

    fn area(&self) -> Area {
        Area::Device
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let startup = match (self.0)() {
            Ok(startup) => startup,
            Err(error) => {
                return finding(Status::Unknown, "clean.startup.unknown".into())
                    .with_evidence(Evidence::new("Reason", error.to_string()));
            }
        };
        let on = startup.items.iter().filter(|item| item.enabled);
        let count = on.clone().count().to_string();
        let slow: Vec<&Item> =
            on.filter(|item| item.slowed_by_ms.is_some_and(|ms| ms >= NOTICEABLE_MS)).collect();
        // Having many startup items isn't a fault, so only measured slowness
        // asks for attention.
        let result = match slow.first() {
            Some(slowest) => finding(
                Status::Attention,
                TextRef::new("clean.startup.slow")
                    .with("count", &count)
                    .with("app", readable_name(&slowest.name))
                    .with("seconds", seconds(slowest.slowed_by_ms.unwrap_or_default())),
            ),
            None => {
                finding(Status::Info, TextRef::new("clean.startup.count").with("count", &count))
            }
        };
        slow.iter().fold(result, |finding, item| {
            let time = seconds(item.slowed_by_ms.unwrap_or_default());
            finding.with_evidence(Evidence::new(item.name.clone(), format!("{time} s slower")))
        })
    }
}

const NOTICEABLE_MS: u64 = 3000;

fn seconds(ms: u64) -> String {
    ((ms + 500) / 1000).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fake::Fake;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    fn pc() -> Fake {
        Fake::default()
            .set(Hive::CurrentUser, RUN, "OneDrive", r#""C:\Apps\OneDrive.exe" /background"#)
            .set(Hive::CurrentUser, RUN, "Chat", r"C:\My Apps\Chat.exe --hidden")
            .set(Hive::CurrentUser, APPROVED, "Chat", vec![3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])
            .set(Hive::CurrentUser, APPROVED, "OneDrive", vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .set(Hive::LocalMachine, RUN, "Audio", r"C:\Windows\audio.exe")
    }

    fn slow(program: &str, ms: u32) -> String {
        format!("<Data Name='Name'>{program}</Data><Data Name='DegradationTime'>{ms}</Data>")
    }

    #[test]
    fn items_come_with_their_switch() {
        let startup = list(&pc(), &Folders::default()).unwrap();
        let seen: Vec<(&str, bool, bool)> = startup
            .items
            .iter()
            .map(|item| (item.name.as_str(), item.enabled, item.needs_admin))
            .collect();
        assert_eq!(
            seen,
            [("Audio", true, true), ("Chat", false, false), ("OneDrive", true, false)]
        );
        // The fake has no event log, so there is a reason instead of a number.
        assert!(startup.not_measured.is_some());
        assert_eq!(startup.items[0].slowed_by_ms, None);
    }

    #[test]
    fn measurements_are_matched_to_their_program() {
        let pc = pc().log(
            MEASUREMENTS,
            Ok(vec![slow("OneDrive.exe", 6400), slow("onedrive.exe", 100), slow("rive.exe", 9)]),
        );
        let startup = list(&pc, &Folders::default()).unwrap();
        assert_eq!(startup.items[0].name, "OneDrive");
        assert_eq!(startup.items[0].slowed_by_ms, Some(6400));
        assert!(startup.items[1..].iter().all(|item| item.slowed_by_ms.is_none()));

        let finding = StartupCheck(move || list(&pc, &Folders::default())).run();
        assert_eq!(finding.status, Status::Attention);
        assert_eq!(finding.text.params["seconds"], "6");
        assert_eq!(finding.text.params["count"], "2");
    }

    #[test]
    fn startup_folders_are_listed() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Tool.lnk"), b"").unwrap();
        std::fs::write(folder.path().join("desktop.ini"), b"").unwrap();
        let folders = Folders { user: Some(folder.path().to_owned()), pc: None };
        let startup = list(&Fake::default(), &folders).unwrap();
        assert_eq!(startup.items.len(), 1);
        assert_eq!(startup.items[0].name, "Tool.lnk");
        assert_eq!(startup.items[0].source, Source::UserFolder);
    }

    #[test]
    fn people_see_an_app_and_not_its_shortcut_file() {
        assert_eq!(readable_name("Notes.lnk"), "Notes");
        assert_eq!(readable_name("Paint.NET"), "Paint.NET");
        assert_eq!(readable_name(".lnk"), ".lnk");
    }

    #[test]
    fn programs_are_found_in_command_lines() {
        assert!(starts_program(r#""C:\A b\App.exe" -x"#, "app.exe"));
        assert!(starts_program(r"C:\A b\App.exe -x", "App.exe"));
        assert!(!starts_program(r"C:\MyApp.exe", "App.exe"));
        assert!(!starts_program(r"C:\App.exe", ""));
    }

    #[test]
    fn an_unreadable_list_is_unknown() {
        let pc = pc().deny(Hive::LocalMachine, RUN, ReadError::Denied);
        let finding = StartupCheck(move || list(&pc, &Folders::default())).run();
        assert_eq!(finding.status, Status::Unknown);
    }
}

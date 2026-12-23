//! Program folders that nothing Hüter can see still uses.
//!
//! This only lists them. Windows keeps no full record of which program files
//! are needed, so "nothing points here" is a reason to look, not proof, and
//! [`crate::orphaned`] asks for much more before one may be moved. It leans
//! towards saying nothing: a folder is left out if anything might use it, if it
//! changed lately, or if any of it can't be read.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use hu_cleaner::survey::survey;
use hu_cleaner::{Control, Locations, path_serde};
use hu_sysinfo::probe::{Hive, Probe, Value};
use serde::Serialize;

use crate::installed::App;
use crate::names;

/// A folder that changed more recently than this counts as in use.
const QUIET: Duration = Duration::from_secs(180 * 24 * 60 * 60);
/// A folder with more files than this isn't judged.
const MOST_FILES: u64 = 20_000;

/// Folders that Windows or many programs share. Names that start with
/// "windows" or "microsoft" are left out too.
const SHARED: &[&str] = &[
    "common files",
    "dotnet",
    "huter",
    "hueter home",
    "installshield installation information",
    "internet explorer",
    "modifiablewindowsapps",
    "msbuild",
    "package cache",
    "packages",
    "programs",
    "reference assemblies",
    "temp",
    "uninstall information",
];

const CURRENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion";
const CURRENT_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Unused {
    pub folder: String,
    pub bytes: u64,
    /// How many `.exe` and `.dll` files it holds.
    pub programs: u64,
    /// When a file in it was last made or written, in seconds since 1970.
    pub newest: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/", rename = "UnusedSearch"))]
pub struct Search {
    /// The largest first.
    pub folders: Vec<Unused>,
    /// Places that couldn't be asked, so something there may use a folder.
    pub not_checked: Vec<String>,
}

/// Everything found on this PC that names a program's folder.
#[derive(Debug, Default)]
pub struct References {
    texts: Vec<String>,
    not_checked: Vec<String>,
}

impl References {
    /// Takes a command line, a path or a list of paths, as Windows stores it.
    pub fn add(&mut self, text: &str, locations: &Locations) {
        if !text.is_empty() {
            self.texts.push(plain(&expand(text, locations)));
        }
    }

    pub fn could_not_check(&mut self, what: &str) {
        if !self.not_checked.iter().any(|known| known == what) {
            self.not_checked.push(what.to_owned());
        }
    }

    fn points_into(&self, folder: &Path) -> bool {
        let folder = plain(&path_serde::readable(folder));
        let inside = format!("{folder}\\");
        self.texts.iter().filter(|text| text.contains(&folder)).any(|text| {
            text.contains(&inside)
                // The folder itself, alone or in a list such as `PATH`.
                || text.split(';').any(|part| {
                    part.trim_start_matches([' ', '"']).trim_end_matches([' ', '"', '\\']) == folder
                })
        })
    }
}

/// Lower case with Windows' separators and no long-path prefix, so that two
/// spellings compare equal.
fn plain(text: &str) -> String {
    text.to_lowercase().replace('/', "\\").replace(r"\\?\", "")
}

/// Fills in the variables that stand for well-known folders.
fn expand(text: &str, locations: &Locations) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let profile = locations.local_app_data.as_deref().and_then(|path| path.ancestors().nth(2));
    let windows = locations.windows.as_deref();
    let known = [
        ("%localappdata%", locations.local_app_data.as_deref()),
        ("%appdata%", locations.roaming_app_data.as_deref()),
        ("%programdata%", locations.program_data.as_deref()),
        ("%allusersprofile%", locations.program_data.as_deref()),
        ("%programfiles%", locations.program_files.first().map(PathBuf::as_path)),
        ("%programw6432%", locations.program_files.first().map(PathBuf::as_path)),
        ("%programfiles(x86)%", locations.program_files.last().map(PathBuf::as_path)),
        ("%userprofile%", profile),
        ("%systemroot%", windows),
        ("%windir%", windows),
    ];
    let mut text = text.to_lowercase();
    for (variable, folder) in known {
        if let Some(folder) = folder {
            text = text.replace(variable, &path_serde::readable(folder));
        }
    }
    text
}

/// Adds what only Windows itself can list: shortcuts and scheduled tasks.
pub fn add_shortcuts_and_tasks(found: &mut References, locations: &Locations) {
    add_startup_scripts(found, locations);
    #[cfg(windows)]
    {
        for target in crate::windows::every_shortcut_target() {
            found.add(&path_serde::readable(&target), locations);
        }
        match crate::windows::scheduled_tasks() {
            // The tool writes XML, where these two are spelled out.
            Some(tasks) => {
                found.add(&tasks.replace("&amp;", "&").replace("&apos;", "'"), locations);
            }
            None => found.could_not_check("scheduled tasks"),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = locations;
        found.could_not_check("shortcuts and scheduled tasks");
    }
}

/// Scripts that run at sign-in name what they start.
fn add_startup_scripts(found: &mut References, locations: &Locations) {
    let menu = ["Microsoft", "Windows", "Start Menu", "Programs", "Startup"];
    for base in [&locations.roaming_app_data, &locations.program_data].into_iter().flatten() {
        let folder = menu.iter().fold(base.clone(), |path, part| path.join(part));
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for path in entries.flatten().map(|entry| entry.path()) {
            let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if ["bat", "cmd", "js", "ps1", "vbs", "wsf"].contains(&kind.as_str()) {
                match fs::read(&path) {
                    Ok(text) => found.add(&String::from_utf8_lossy(&text), locations),
                    Err(_) => found.could_not_check("start-up scripts"),
                }
            }
        }
    }
}

/// Asks the registry and Windows' lists of services and running programs.
/// [`add_shortcuts_and_tasks`] asks the rest.
pub fn references(probe: &dyn Probe, installed: &[App], locations: &Locations) -> References {
    let mut found = References::default();
    for app in installed {
        for text in [app.folder.as_deref().map(path_serde::readable), app.uninstaller.clone()]
            .into_iter()
            .flatten()
        {
            found.add(&text, locations);
        }
    }

    let mut ok = true;
    for hive in [Hive::CurrentUser, Hive::LocalMachine] {
        // Programs that start with Windows.
        for base in [CURRENT, CURRENT_32] {
            for list in ["Run", "RunOnce"] {
                match probe.values(hive, &format!(r"{base}\{list}")) {
                    Ok(values) => {
                        for value in values.unwrap_or_default().into_values() {
                            add_value(&mut found, &value, locations);
                        }
                    }
                    Err(_) => ok = false,
                }
            }
            // Programs that can be started by name.
            ok &= each_key(probe, hive, &format!(r"{base}\App Paths"), |key| {
                for name in ["", "Path"] {
                    add_key(&mut found, probe, hive, &key, name, locations);
                }
            });
        }
        // Parts that other programs load, and the programs that open files
        // and links.
        for classes in [r"SOFTWARE\Classes", r"SOFTWARE\Classes\WOW6432Node"] {
            ok &= each_key(probe, hive, &format!(r"{classes}\CLSID"), |key| {
                for server in ["InprocServer32", "LocalServer32"] {
                    let server = format!(r"{key}\{server}");
                    // The second names a .NET part that Windows loads by path.
                    for name in ["", "CodeBase"] {
                        add_key(&mut found, probe, hive, &server, name, locations);
                    }
                }
            });
        }
        for classes in [r"SOFTWARE\Classes", r"SOFTWARE\Classes\Applications"] {
            ok &= each_key(probe, hive, classes, |key| {
                let command = format!(r"{key}\shell\open\command");
                add_key(&mut found, probe, hive, &command, "", locations);
            });
        }
    }
    for hive in [Hive::CurrentUser, Hive::LocalMachine] {
        // Helpers that web browsers start.
        for browser in [r"Google\Chrome", r"Microsoft\Edge", "Mozilla"] {
            let hosts = format!(r"SOFTWARE\{browser}\NativeMessagingHosts");
            ok &= each_key(probe, hive, &hosts, |key| {
                add_key(&mut found, probe, hive, &key, "", locations);
            });
        }
    }
    // Apps from the Store.
    let packages = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    ok &= each_key(probe, Hive::CurrentUser, packages, |key| {
        add_key(&mut found, probe, Hive::CurrentUser, &key, "PackageRootFolder", locations);
    });
    // Libraries Windows loads into other programs.
    let windows = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Windows";
    add_key(&mut found, probe, Hive::LocalMachine, windows, "AppInit_DLLs", locations);
    // `PATH`, and variables that say where a tool is kept.
    for (hive, key) in [
        (Hive::LocalMachine, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
        (Hive::CurrentUser, "Environment"),
    ] {
        match probe.values(hive, key) {
            Ok(values) => {
                for value in values.unwrap_or_default().into_values() {
                    add_value(&mut found, &value, locations);
                }
            }
            Err(_) => ok = false,
        }
    }
    ok &= installed_files(&mut found, probe, locations);
    if !ok {
        found.could_not_check("parts of the registry");
    }

    for (what, class, properties) in [
        ("services", "Win32_Service", "PathName"),
        ("drivers", "Win32_SystemDriver", "PathName"),
        ("running programs", "Win32_Process", "ExecutablePath, CommandLine"),
    ] {
        match probe.query(r"ROOT\CIMV2", &format!("SELECT {properties} FROM {class}")) {
            Ok(rows) => {
                for value in rows.iter().flat_map(|row| row.0.values()) {
                    add_value(&mut found, value, locations);
                }
            }
            Err(_) => found.could_not_check(what),
        }
    }
    found
}

/// What Windows Installer put where. Many of its apps name no folder.
fn installed_files(found: &mut References, probe: &dyn Probe, locations: &Locations) -> bool {
    let users = format!(r"{CURRENT}\Installer\UserData");
    let mut ok = true;
    let listed = each_key(probe, Hive::LocalMachine, &users, |user| {
        ok &= each_key(probe, Hive::LocalMachine, &format!(r"{user}\Components"), |component| {
            // A few are closed to everyone.
            let Ok(Some(values)) = probe.values(Hive::LocalMachine, &component) else {
                return;
            };
            for value in values.into_values() {
                if let Value::Text(path) = value {
                    // Some are written `C?\...`.
                    found.add(&path.replacen("?\\", ":\\", 1), locations);
                }
            }
        });
    });
    listed && ok
}

fn add_value(found: &mut References, value: &Value, locations: &Locations) {
    if let Value::Text(text) = value {
        found.add(text, locations);
    }
}

fn add_key(
    found: &mut References,
    probe: &dyn Probe,
    hive: Hive,
    key: &str,
    name: &str,
    locations: &Locations,
) {
    // Most keys have no such value, and a few are closed to everyone.
    if let Ok(Some(text)) = probe.text(hive, key, name) {
        found.add(&text, locations);
    }
}

/// Visits each key below `key`. `false` if the list couldn't be read.
fn each_key(probe: &dyn Probe, hive: Hive, key: &str, mut visit: impl FnMut(String)) -> bool {
    match probe.subkeys(hive, key) {
        Ok(names) => {
            for name in names.unwrap_or_default() {
                visit(format!(r"{key}\{name}"));
            }
            true
        }
        Err(_) => false,
    }
}

/// Who a program file says made it. `None` if it doesn't say, or away from
/// Windows.
pub fn maker(program: &Path) -> Option<String> {
    #[cfg(windows)]
    return crate::windows::company(program);
    #[cfg(not(windows))]
    {
        let _ = program;
        None
    }
}

/// Parts of Windows often have no uninstall entry and nothing pointing at them,
/// so a folder is left out if half or more of the programs that name a maker
/// name Microsoft. Not every one: most apps bring a few of Microsoft's
/// libraries with them.
fn mostly_microsoft(programs: &[PathBuf], maker: &dyn Fn(&Path) -> Option<String>) -> bool {
    let makers: Vec<String> = programs.iter().filter_map(|program| maker(program)).collect();
    let microsoft =
        makers.iter().filter(|maker| maker.to_lowercase().contains("microsoft")).count();
    microsoft > 0 && microsoft * 2 >= makers.len()
}

/// Looks for unused program folders. Changes nothing. `maker` is [`maker`],
/// except in tests.
pub fn find(
    installed: &[App],
    references: &References,
    locations: &Locations,
    maker: &dyn Fn(&Path) -> Option<String>,
    control: &Control<'_>,
    now: SystemTime,
) -> Search {
    let claimed: Vec<String> = installed
        .iter()
        .flat_map(|app| names::places(&app.name, app.publisher.as_deref()))
        .filter_map(|place| place.first().map(|name| name.to_lowercase()))
        .collect();
    let mut folders: Vec<Unused> = candidates(locations)
        .into_iter()
        .filter(|folder| {
            let name = folder.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            !SHARED.contains(&name.as_str())
                && !name.starts_with("windows")
                && !name.starts_with("microsoft")
                && !claimed.contains(&name)
                && !references.points_into(folder)
        })
        .filter_map(|folder| {
            let found = survey(&folder, MOST_FILES, now.checked_sub(QUIET)?, control)?;
            // Only folders with libraries: the point is program files that
            // were left behind, not anybody's data.
            (found.libraries > 0 && !mostly_microsoft(&found.samples, maker)).then(|| Unused {
                folder: path_serde::readable(&folder),
                bytes: found.bytes,
                programs: found.programs,
                newest: found
                    .newest
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            })
        })
        .collect();
    folders.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.folder.cmp(&b.folder)));
    Search { folders, not_checked: references.not_checked.clone() }
}

/// The folders where programs are put, one level down. Links are not followed.
fn candidates(locations: &Locations) -> Vec<PathBuf> {
    let local_programs = locations.local_app_data.as_ref().map(|local| local.join("Programs"));
    [&locations.local_app_data, &locations.roaming_app_data, &locations.program_data]
        .into_iter()
        .chain([&local_programs])
        .flatten()
        .chain(&locations.program_files)
        .filter_map(|base| fs::read_dir(base).ok())
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use hu_sysinfo::probe::fake::{Fake, row};

    use super::*;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    /// A pretend PC, looked at long enough after its files were made.
    fn pc() -> (tempfile::TempDir, Locations, SystemTime) {
        let root = tempfile::tempdir().unwrap();
        let locations = Locations::below(&root.path().canonicalize().unwrap());
        (root, locations, SystemTime::now() + 200 * DAY)
    }

    fn file(folder: &Path, name: &str) -> PathBuf {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join(name);
        fs::write(&path, b"harmless").unwrap();
        path
    }

    fn program_files(locations: &Locations, name: &str) -> PathBuf {
        locations.program_files[0].join(name)
    }

    fn app(name: &str) -> App {
        App {
            id: name.to_owned(),
            name: name.to_owned(),
            version: None,
            publisher: None,
            bytes: None,
            installed_on: None,
            for_everyone: false,
            can_uninstall: true,
            folder: None,
            uninstaller: None,
            product_code: None,
        }
    }

    fn names(search: &Search) -> Vec<String> {
        search
            .folders
            .iter()
            .map(|unused| plain(&unused.folder).rsplit('\\').next().unwrap().to_owned())
            .collect()
    }

    fn look(probe: &Fake, installed: &[App], locations: &Locations, now: SystemTime) -> Search {
        let references = references(probe, installed, locations);
        find(installed, &references, locations, &says, &Control::unattended(), now)
    }

    /// A pretend program "says" who made it by its name.
    fn says(program: &Path) -> Option<String> {
        let name = program.file_name()?.to_string_lossy().into_owned();
        let maker = name.strip_prefix("by ")?.split('.').next()?;
        Some(format!("{maker} Corporation"))
    }

    #[test]
    fn only_a_quiet_folder_that_nothing_points_at_is_listed() {
        let (_root, locations, now) = pc();
        let left = program_files(&locations, "Old Thing");
        file(&left, "old.dll");
        file(&left.join("deeper"), "helper.EXE");

        let service = program_files(&locations, "Has Service");
        file(&service, "s.dll");
        let on_path = program_files(&locations, "On Path");
        file(&on_path, "p.dll");
        let starts = locations.local_app_data.as_ref().unwrap().join("Programs").join("Starts");
        file(&starts, "r.dll");
        file(&program_files(&locations, "Known App"), "k.dll");
        file(&program_files(&locations, "Microsoft Thing"), "m.dll");
        file(&program_files(&locations, "Common Files"), "c.dll");
        file(&program_files(&locations, "Only Data"), "saved game.txt");
        // Half of what says anything says Microsoft, so it is Windows' own.
        let feature = program_files(&locations, "Web Features");
        file(&feature, "by Microsoft.dll");
        file(&feature, "by Contoso.dll");
        let installed = program_files(&locations, "Put There");
        file(&installed, "i.dll");
        let tool = program_files(&locations, "Tool Kit");
        file(&tool, "t.dll");
        let fresh = file(&program_files(&locations, "Fresh"), "f.dll");
        File::options().write(true).open(fresh).unwrap().set_modified(now - 10 * DAY).unwrap();

        let probe = Fake::default()
            .class(
                "Win32_Service",
                Ok(vec![row([(
                    "PathName",
                    Value::Text(format!("\"{}\" -k", service.join("s.exe").display())),
                )])]),
            )
            .class("Win32_SystemDriver", Ok(Vec::new()))
            .class("Win32_Process", Ok(Vec::new()))
            .set(
                Hive::LocalMachine,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                "Path",
                Value::Text(format!(r"C:\Windows;{}\", on_path.display())),
            )
            .set(
                Hive::LocalMachine,
                &format!(r"{CURRENT}\Installer\UserData\S-1-5-18\Components\ABC"),
                "DEF",
                Value::Text(installed.join("i.dll").display().to_string()),
            )
            .set(
                Hive::CurrentUser,
                "Environment",
                "TOOL_HOME",
                Value::Text(tool.display().to_string()),
            )
            .set(
                Hive::CurrentUser,
                &format!(r"{CURRENT}\Run"),
                "Starts",
                Value::Text(r"%LocalAppData%\Programs\Starts\r.exe --quiet".to_owned()),
            );

        // An app that brings a Microsoft library along is still listed.
        file(&left, "by Microsoft.dll");
        file(&left, "by Contoso.dll");
        file(&left, "by Fabrikam.dll");

        let search = look(&probe, &[app("Known App 2.1")], &locations, now);

        assert_eq!(names(&search), ["old thing"]);
        assert_eq!((search.folders[0].programs, search.folders[0].bytes), (5, 40));
        assert!(search.not_checked.is_empty(), "{:?}", search.not_checked);
    }

    #[test]
    fn a_folder_is_recognised_however_windows_writes_it() {
        let written = [
            r"\\?\C:\Tools\Kit",
            r#""C:\Tools\Kit\""#,
            r"C:\Windows;C:\TOOLS\kit;",
            "C:/Tools/Kit/run.exe -x",
        ];
        for text in written {
            let mut found = References::default();
            found.add(text, &Locations::default());
            assert!(found.points_into(Path::new(r"C:\Tools\Kit")), "{text}");
        }
        let mut found = References::default();
        found.add(r"C:\Tools\Kit Two\run.exe", &Locations::default());
        assert!(!found.points_into(Path::new(r"C:\Tools\Kit")));
    }

    #[test]
    fn what_could_not_be_asked_is_said() {
        let (_root, locations, now) = pc();
        let probe = Fake::default()
            .class("Win32_Process", Ok(Vec::new()))
            .class("Win32_SystemDriver", Ok(Vec::new()));
        let search = look(&probe, &[], &locations, now);
        assert_eq!(search.not_checked, ["services"]);
    }

    #[test]
    fn a_folder_changed_lately_or_too_big_to_judge_is_left_out() {
        let (_root, locations, _) = pc();
        file(&program_files(&locations, "New"), "n.dll");
        let search = find(
            &[],
            &References::default(),
            &locations,
            &says,
            &Control::unattended(),
            SystemTime::now(),
        );
        assert!(search.folders.is_empty());

        let big = program_files(&locations, "New");
        file(&big, "second.dll");
        let later = SystemTime::now() + DAY;
        assert!(survey(&big, 2, later, &Control::unattended()).is_some());
        assert_eq!(survey(&big, 1, later, &Control::unattended()), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_not_followed() {
        let (_root, locations, now) = pc();
        let elsewhere = locations.personal[0].clone();
        file(&elsewhere, "mine.dll");
        fs::create_dir_all(&locations.program_files[0]).unwrap();
        std::os::unix::fs::symlink(&elsewhere, program_files(&locations, "Linked")).unwrap();
        let search =
            find(&[], &References::default(), &locations, &says, &Control::unattended(), now);
        assert!(search.folders.is_empty());
    }
}

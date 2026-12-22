//! Installs a pretend app, starts its uninstaller, clears up what it leaves
//! behind, and puts that back. Everything is in the current user's own folders
//! and registry, and is removed at the end.
//!
//! `cargo run -p hu-apps --example test_app -- --yes`
#![allow(clippy::unwrap_used)]

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() != Some("--yes") {
        eprintln!("This writes to your own registry and Start menu. Add --yes to go on.");
        std::process::exit(2);
    }
    windows::run();
}

#[cfg(not(windows))]
fn main() {
    println!("This only does something on Windows.");
}

#[cfg(windows)]
mod windows {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant, SystemTime};

    use hu_apps::installed::{self, App};
    use hu_apps::{keys, leftovers, uninstall};
    use hu_cleaner::holding::IfTaken;
    use hu_cleaner::{Control, Guard, HoldingArea, Locations, left_behind};
    use windows_registry::CURRENT_USER;

    const NAME: &str = "Hueter Test Painter";
    const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\HueterTestPainter";
    const SETTINGS: &str = r"Software\Hueter Test\Hueter Test Painter";

    fn write(path: &Path, content: &str) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
        path.to_owned()
    }

    fn find() -> Option<App> {
        let apps = installed::list(&*hu_sysinfo::probe::this_pc()).unwrap();
        println!("{} apps are installed", apps.len());
        apps.into_iter().find(|app| app.name.starts_with(NAME))
    }

    fn shortcut(at: &Path, to: &Path) {
        let script = format!(
            "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
             $s.TargetPath = '{}'; $s.Save()",
            at.display(),
            to.display()
        );
        let made = Command::new("powershell").args(["-NoProfile", "-Command", &script]).status();
        assert!(made.unwrap().success());
    }

    pub fn run() {
        let locations = Locations::of_this_pc();
        let local = locations.local_app_data.clone().unwrap();
        let roaming = locations.roaming_app_data.clone().unwrap();
        // With spaces, and with an uninstaller that takes a moment.
        let home = local.join("Programs").join(NAME);
        let program = write(&home.join("painter.exe"), "not a real program");
        let left = [
            write(&home.join("plugins/left.dll"), "left"),
            write(&roaming.join("Hueter Test").join(NAME).join("settings.ini"), "blue"),
            write(&local.join(NAME).join("cache/1.bin"), "cache"),
        ];
        let other = write(&roaming.join("Hueter Test/Other App/keep.ini"), "keep");
        let link = roaming.join(r"Microsoft\Windows\Start Menu\Programs").join("Painter.lnk");
        shortcut(&link, &program);
        let settings = CURRENT_USER.create(SETTINGS).unwrap();
        settings.set_string("colour", "blue").unwrap();
        settings.create("Brushes").unwrap().set_u32("size", 7).unwrap();
        let uninstaller = write(
            &home.join("remove it.cmd"),
            &format!(
                "@echo off\r\nping -n 3 127.0.0.1 >nul\r\ndel \"{}\"\r\n\
                 reg delete \"HKCU\\{ENTRY}\" /f >nul\r\n",
                program.display()
            ),
        );
        let entry = CURRENT_USER.create(ENTRY).unwrap();
        entry.set_string("DisplayName", format!("{NAME} 1.2.3 (x64)")).unwrap();
        entry.set_string("Publisher", "Hueter Test Ltd.").unwrap();
        entry.set_string("InstallLocation", home.to_str().unwrap()).unwrap();
        let command = format!("cmd.exe /d /c \"\"{}\"\"", uninstaller.display());
        entry.set_string("UninstallString", &command).unwrap();
        drop(entry);

        let app = find().expect("the app is listed");
        println!("{app:?}");
        uninstall::start(&app).unwrap();
        let started = Instant::now();
        while find().is_some() {
            assert!(started.elapsed() < Duration::from_secs(60), "the uninstaller never finished");
            std::thread::sleep(Duration::from_secs(1));
        }
        println!("ok: its own uninstaller ran");

        let own = tempfile::tempdir().unwrap();
        let holding = HoldingArea::open(own.path()).unwrap();
        let guard = Guard::new(&locations, &[own.path()]);
        let control = Control::unattended();
        let look = || {
            let installed = installed::list(&*hu_sysinfo::probe::this_pc()).unwrap();
            let shortcuts = leftovers::shortcuts();
            println!("{} shortcuts read", shortcuts.len());
            leftovers::find(&app, &installed, &shortcuts, &locations, &guard, &control)
        };
        let found = look();
        for folder in &found.folders {
            println!("  folder {} with {} files", folder.path().display(), folder.files());
        }
        println!("  shortcuts {:?}\n  keys {:?}", found.shortcuts, found.keys);
        assert_eq!((found.folders.len(), found.shortcuts.len(), found.keys.len()), (3, 1, 1));
        println!("ok: everything it left was found");

        let folders: Vec<_> = found.folders.iter().collect();
        let shortcuts: Vec<_> = found.shortcuts.iter().collect();
        let now = SystemTime::now();
        let moved =
            left_behind::hold(&folders, &shortcuts, &guard, &holding, &control, now).unwrap();
        assert_eq!(moved.skipped, []);
        keys::remove(&found.keys[0]).unwrap();
        assert!(!home.exists() && !link.exists() && other.exists());
        let rest = look();
        assert_eq!((rest.folders.len(), rest.shortcuts.len(), rest.keys.len()), (0, 0, 0));
        println!("ok: nothing of it is left, and its neighbour is untouched");

        holding.restore(moved.batch.unwrap(), None, IfTaken::Skip).unwrap();
        keys::undo(&found.keys[0]).unwrap();
        assert!(left.iter().all(|file| file.is_file()) && link.is_file());
        assert_eq!(settings_colour(), "blue");
        println!("ok: undo brought it all back");

        fs::remove_dir_all(&home).unwrap();
        fs::remove_dir_all(local.join(NAME)).unwrap();
        fs::remove_dir_all(roaming.join("Hueter Test")).unwrap();
        fs::remove_file(link).unwrap();
        CURRENT_USER.remove_tree(r"Software\Hueter Test").unwrap();
    }

    fn settings_colour() -> String {
        CURRENT_USER.open(SETTINGS).unwrap().get_string("colour").unwrap()
    }
}

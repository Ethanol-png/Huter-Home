//! Finding what a removed app left behind, on a pretend PC.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use hu_apps::installed::App;
use hu_apps::leftovers::{Leftovers, Shortcut, find};
use hu_cleaner::{Control, Guard, Locations};
use proptest::prelude::*;

struct Pc {
    _folder: tempfile::TempDir,
    root: PathBuf,
    locations: Locations,
    guard: Guard,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(folder.path()).unwrap();
        let locations = Locations::below(&root);
        let own = locations.local_app_data.clone().unwrap().join("Hueter");
        fs::create_dir_all(&own).unwrap();
        for folder in locations.app_data().iter().chain(&locations.personal) {
            fs::create_dir_all(folder).unwrap();
        }
        let guard = Guard::new(&locations, &[&own]);
        Self { _folder: folder, root, locations, guard }
    }

    fn write(&self, path: &str) -> PathBuf {
        let path = self.root.join("Users/sam").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"left").unwrap();
        path
    }

    fn find(&self, app: &App, installed: &[App], shortcuts: &[Shortcut]) -> Leftovers {
        let control = Control::unattended();
        find(app, installed, shortcuts, &self.locations, &self.guard, &control)
    }

    /// The folders found, below the user's own.
    fn folders(&self, app: &App, installed: &[App]) -> BTreeSet<String> {
        let user = self.root.join("Users/sam");
        self.find(app, installed, &[])
            .folders
            .iter()
            .map(|left| left.path().strip_prefix(&user).unwrap().to_string_lossy().into_owned())
            .map(|path| path.replace('\\', "/"))
            .collect()
    }
}

fn app(name: &str, publisher: &str) -> App {
    App {
        id: format!("user/{name}"),
        name: name.to_owned(),
        version: None,
        publisher: Some(publisher.to_owned()).filter(|name| !name.is_empty()),
        bytes: None,
        installed_on: None,
        for_everyone: false,
        can_uninstall: true,
        folder: None,
        uninstaller: None,
        product_code: None,
    }
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn folders_with_the_apps_name_are_found() {
    let pc = Pc::new();
    pc.write("AppData/Roaming/Paint Shop/settings.ini");
    pc.write("AppData/Local/Example/Paint Shop/cache.bin");
    pc.write("AppData/LocalLow/Paint Shop/save.dat");
    pc.write("AppData/Local/Programs/Paint Shop/left.dll");
    pc.write("AppData/Roaming/Paint Shop Pro/settings.ini");
    pc.write("AppData/Roaming/Example/Other/settings.ini");
    pc.write("Documents/Paint Shop/picture.png");
    assert_eq!(
        pc.folders(&app("Paint Shop 3.1 (x64)", "Example Ltd."), &[]),
        set(&[
            "AppData/Roaming/Paint Shop",
            "AppData/Local/Example/Paint Shop",
            "AppData/LocalLow/Paint Shop",
            "AppData/Local/Programs/Paint Shop",
        ])
    );
}

#[test]
fn what_another_app_could_use_stays() {
    let pc = Pc::new();
    pc.write("AppData/Local/Python/settings.ini");
    let old = app("Python 3.11.4 (64-bit)", "Python Software Foundation");
    let new = app("Python 3.12.1 (64-bit)", "Python Software Foundation");
    assert!(pc.folders(&old, &[new]).is_empty());
    assert_eq!(pc.folders(&old, &[]), set(&["AppData/Local/Python"]));

    // The folder of a publisher whose other app is still there.
    pc.write("AppData/Local/Example/Reader/data.bin");
    let suite = app("Example", "Example");
    assert!(pc.folders(&suite, &[app("Reader", "Example")]).is_empty());

    // Another app lives inside.
    pc.write("AppData/Roaming/Host/plugins/guest.dll");
    let mut guest = app("Guest", "");
    guest.folder = Some(pc.root.join("Users/sam/AppData/Roaming/Host/plugins"));
    assert!(pc.folders(&app("Host", ""), &[guest]).is_empty());
}

#[test]
fn the_folder_an_app_named_counts_whatever_it_is_called() {
    let pc = Pc::new();
    pc.write("AppData/Local/Programs/psx/left.dll");
    pc.write("Documents/letter.docx");
    let mut paint = app("Paint Shop", "Example");
    paint.folder = Some(pc.root.join("Users/sam/AppData/Local/Programs/psx"));
    assert_eq!(pc.folders(&paint, &[]), set(&["AppData/Local/Programs/psx"]));

    // Some apps name a folder that isn't theirs alone.
    for shared in ["AppData/Local/Programs", "AppData/Local", "", "Documents"] {
        paint.folder = Some(pc.root.join("Users/sam").join(shared));
        assert!(pc.folders(&paint, &[]).is_empty(), "{shared}");
    }
}

#[test]
fn folders_for_everyone_are_named_but_stay() {
    let pc = Pc::new();
    let program = pc.locations.program_files[0].join("Paint Shop");
    fs::create_dir_all(&program).unwrap();
    let found = pc.find(&app("Paint Shop", "Example"), &[], &[]);
    assert!(found.folders.is_empty());
    assert_eq!(found.stays.len(), 1);
    assert!(found.stays[0].why.contains("administrator"));
}

#[test]
fn only_dead_shortcuts_to_this_app_are_found() {
    let pc = Pc::new();
    let home = pc.root.join("Users/sam/AppData/Local/Programs/Paint Shop");
    let alive = pc.write("AppData/Local/Programs/Paint Shop/help.exe");
    let shortcut = |name: &str, opens: &Path| Shortcut {
        path: pc.write(&format!("Desktop/{name}.lnk")),
        opens: opens.to_owned(),
    };
    let shortcuts = [
        shortcut("Paint", &home.join("paint.exe")),
        shortcut("Help", &alive),
        shortcut("Other", &pc.root.join("Users/sam/AppData/Local/Programs/Other/gone.exe")),
    ];
    let mut paint = app("Paint Shop", "Example");
    assert!(pc.find(&paint, &[], &shortcuts).shortcuts.is_empty());
    paint.folder = Some(home);
    let found = pc.find(&paint, &[], &shortcuts);
    assert_eq!(found.shortcuts.len(), 1);
    assert!(found.shortcuts[0].path().ends_with("Paint.lnk"));
}

const NAMES: &[&str] =
    &["Paint", "Paint Shop", "Reader", "Example", "Microsoft", "Programs", "Temp", "App", "Docs"];

fn name() -> impl Strategy<Value = String> {
    prop::sample::select(NAMES).prop_map(str::to_owned)
}

proptest! {
    /// Whatever is installed and whatever lies around: a find never names a
    /// folder of an app that is still there, nor anything shared.
    #[test]
    fn nothing_of_an_installed_app_is_ever_named(
        files in prop::collection::vec((0..3usize, name(), name()), 1..12),
        gone in (name(), name()),
        installed in prop::collection::vec((name(), name()), 0..4),
    ) {
        let pc = Pc::new();
        for (base, first, second) in &files {
            let base = ["Local", "Roaming", "LocalLow"][*base];
            pc.write(&format!("AppData/{base}/{first}/{second}/file.txt"));
        }
        let installed: Vec<App> = installed.iter().map(|(name, by)| app(name, by)).collect();
        for path in pc.folders(&app(&gone.0, &gone.1), &installed) {
            let place: Vec<&str> =
                path.split('/').skip(2).skip_while(|name| *name == "Programs").collect();
            prop_assert!(!["Microsoft", "Temp", "App"].contains(&place[0]), "{path}");
            prop_assert!(place.contains(&gone.0.as_str()), "{path}");
            for other in &installed {
                let own = [&[other.name.as_str()][..],
                    &[other.publisher.as_deref().unwrap_or_default(), &other.name]];
                for own in own.iter().filter(|own| !own.contains(&"App") && !own.contains(&"Microsoft")) {
                    let same = own.iter().zip(&place).all(|(a, b)| a == b);
                    let generic = own.iter().any(|name| ["Programs", "Temp"].contains(name));
                    prop_assert!(generic || !same, "{path} belongs to {}", other.name);
                }
            }
        }
    }
}

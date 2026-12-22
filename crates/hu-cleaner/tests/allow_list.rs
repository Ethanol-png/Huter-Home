//! Property tests: whatever is on the disk, a clean only moves files that a
//! rule names, and a restore puts the PC back exactly as it was.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

mod common;

use std::path::{Path, PathBuf};

use common::{Pc, Snapshot, in_40_days, link_folder, write};
use hu_cleaner::holding::IfTaken;
use hu_cleaner::{Control, Locations, junk};
use proptest::prelude::*;

/// Places a file might be, junk folders and precious ones alike.
const FOLDERS: &[&str] = &[
    "Users/sam/AppData/Local/Temp",
    "Users/sam/AppData/Local/Temp/System32",
    "Users/sam/AppData/Local/CrashDumps",
    "Users/sam/AppData/Local/CrashDumps/keep",
    "Users/sam/AppData/Local/Microsoft/Windows/WER/ReportArchive/app",
    "Users/sam/AppData/Local/Microsoft/Windows/Explorer",
    "Users/sam/AppData/Local/Google/Chrome/User Data/Default",
    "Users/sam/AppData/Local/Google/Chrome/User Data/Default/Network",
    "Users/sam/AppData/Local/Google/Chrome/User Data/Default/Cache/data",
    "Users/sam/AppData/Local/SomeApp",
    "Users/sam/AppData/Local/Temporary",
    "Users/sam/AppData/Roaming/Mozilla/Firefox/Profiles/x.default",
    "Users/sam/Documents",
    "Users/sam/Documents/Temp",
    "Users/other/AppData/Local/Temp",
    "Windows",
    "Windows/System32",
    "Windows/System32/Temp",
    "Windows/WinSxS/Temp",
    "Windows/Temp/nested",
    "Windows/Minidump",
    "Windows/Logs/CBS",
    "Program Files/App",
    "ProgramData/App",
];

const NAMES: &[&str] = &[
    "a.tmp",
    "b.dmp",
    "MEMORY.DMP",
    "kernel32.dll",
    "CbsPersist_1.cab",
    "CBS.log",
    "thumbcache_96.db",
    "Cookies",
    "Cookies-journal",
    "History",
    "Login Data",
    "Bookmarks",
    "Preferences",
    "cookies.sqlite",
    "places.sqlite",
    "key4.db",
    "prefs.js",
    "Übung 日本.txt",
];

/// A second, independent description of what may be cleaned. It's written out
/// in full so that a mistake in the rules can't hide in the test as well.
fn may_be_cleaned(root: &Path, path: &Path) -> bool {
    let below = path.strip_prefix(root).unwrap();
    let text: Vec<&str> = below.iter().map(|part| part.to_str().unwrap()).collect();
    let name = *text.last().unwrap();
    let precious =
        ["Login Data", "Bookmarks", "Preferences", "places.sqlite", "key4.db", "prefs.js"];
    if precious.contains(&name) {
        return false;
    }
    match text.as_slice() {
        ["Users", "sam", "AppData", "Local", rest @ ..] => match rest {
            ["Temp", _, ..] | ["D3DSCache", _, ..] => true,
            ["CrashDumps", file] => file.ends_with(".dmp") || file.ends_with(".DMP"),
            ["Microsoft", "Windows", "WER", "ReportArchive", _, ..] => true,
            ["Microsoft", "Windows", "Explorer", file] => file.starts_with("thumbcache_"),
            ["Google", "Chrome", "User Data", "Default", rest @ ..] => matches!(
                rest,
                ["Cache" | "Code Cache" | "Sessions", _, ..]
                    | ["History" | "Visited Links" | "History-journal"]
                    | ["Network", "Cookies" | "Cookies-journal"]
            ),
            _ => false,
        },
        ["Users", "sam", "AppData", "Roaming", "Mozilla", "Firefox", "Profiles", _, file] => {
            *file == "cookies.sqlite"
        }
        ["Windows", "MEMORY.DMP"] | ["Windows", "Temp", _, ..] => true,
        ["Windows", "Minidump", file] => file.ends_with(".dmp") || file.ends_with(".DMP"),
        ["Windows", "Logs", "CBS", file] => file.starts_with("CbsPersist_"),
        ["ProgramData", "Microsoft", "Windows", "WER", "ReportArchive", _, ..] => true,
        _ => false,
    }
}

fn files() -> impl Strategy<Value = Vec<(usize, usize, Vec<u8>)>> {
    let content = prop::collection::vec(any::<u8>(), 0..64);
    prop::collection::vec((0..FOLDERS.len(), 0..NAMES.len(), content), 1..40)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_clean_touches_only_what_a_rule_names(
        files in files(),
        links in prop::collection::vec((0..FOLDERS.len(), 0..FOLDERS.len()), 0..4),
        ticked in prop::collection::vec(any::<bool>(), 64),
    ) {
        let pc = Pc::new();
        for (folder, name, content) in &files {
            write(&pc.root.join(FOLDERS[*folder]).join(NAMES[*name]), content);
        }
        for (index, (from, to)) in links.iter().enumerate() {
            let target = pc.root.join(FOLDERS[*to]);
            let link = pc.root.join(FOLDERS[*from]).join(format!("link{index}"));
            if target.is_dir() && link.parent().unwrap().is_dir() {
                link_folder(&target, &link);
            }
        }
        let before = pc.snapshot();

        let control = Control::unattended();
        let preview = junk::preview(pc.rules(), &pc.guard, &control, in_40_days());
        let chosen = preview
            .items()
            .iter()
            .filter(|item| ticked[item.id as usize % ticked.len()])
            .map(|item| item.id)
            .collect();
        prop_assert_eq!(&pc.snapshot(), &before, "a preview changed something");

        let cleaned =
            junk::apply(&preview, &chosen, &pc.guard, &pc.holding, &control, in_40_days()).unwrap();
        let after = pc.snapshot();
        let gone = missing(&before, &after);
        for path in &gone {
            prop_assert!(may_be_cleaned(&pc.root, path), "{} went missing", path.display());
        }
        let approved: Vec<PathBuf> = preview
            .items()
            .iter()
            .filter(|item| chosen.contains(&item.id))
            .flat_map(|item| item.paths().map(Path::to_owned))
            .collect();
        prop_assert_eq!(gone.len() as u64, cleaned.moved.files);
        prop_assert!(gone.iter().all(|path| approved.contains(path)));
        for (path, content) in &after {
            prop_assert_eq!(before.get(path), Some(content), "{} changed", path.display());
        }

        if let Some(batch) = cleaned.moved.batch {
            let restored = pc.holding.restore(batch, None, IfTaken::Skip).unwrap();
            prop_assert_eq!(restored.skipped, vec![]);
        }
        prop_assert_eq!(pc.snapshot(), before);
    }

    #[test]
    fn made_up_paths_are_refused(parts in prop::collection::vec(
        prop_oneof![
            Just("..".to_owned()), Just(".".to_owned()), Just("Temp".to_owned()),
            Just("System32".to_owned()), Just("a.tmp:stream".to_owned()), Just("C:".to_owned()),
            Just(r"\\?\GLOBALROOT".to_owned()), Just("NUL".to_owned()), "[a-zA-Z0-9 ._~:]{1,12}",
        ], 1..8))
    {
        let pc = Pc::new();
        write(&pc.documents("a.tmp"), b"mine");
        write(&pc.windows("System32/a.tmp"), b"system");
        for rule in pc.rules() {
            let Ok(Some(folder)) = pc.guard.folder(&rule) else { continue };
            for start in [folder.path().to_owned(), pc.root.clone(), PathBuf::new()] {
                let path = parts.iter().fold(start, |path, part| path.join(part));
                if let Ok(checked) = pc.guard.check(&rule, &folder, &path) {
                    let real = std::fs::canonicalize(checked.path()).unwrap();
                    prop_assert!(may_be_cleaned(&pc.root, &real), "{} passed", path.display());
                }
            }
        }
    }
}

fn missing(before: &Snapshot, after: &Snapshot) -> Vec<PathBuf> {
    before
        .iter()
        .filter(|(path, content)| content.is_some() && !after.contains_key(*path))
        .map(|(path, _)| path.clone())
        .collect()
}

/// The real folders of this PC: no rule may start in a protected one.
#[test]
fn the_rules_make_sense_on_this_pc() {
    let locations = Locations::of_this_pc();
    let guard = hu_cleaner::Guard::new(&locations, &[]);
    let rules = hu_cleaner::rules::all(&locations);
    if cfg!(windows) {
        assert!(rules.iter().any(|rule| rule.id == "user-temp"));
    } else {
        assert!(rules.is_empty());
    }
    for rule in rules {
        assert_ne!(
            guard.folder(&rule).err(),
            Some(hu_cleaner::SkipReason::Protected),
            "{}",
            rule.key()
        );
    }
}

//! Sign-ins, passwords and bookmarks survive a clean the user didn't change.
#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

mod common;

use std::fs;

use common::{Pc, in_40_days, write};
use hu_cleaner::holding::IfTaken;
use hu_cleaner::rules::Caution;
use hu_cleaner::{Control, junk};

const CHROME: &str = "Google/Chrome/User Data";
const FIREFOX: &str = "Mozilla/Firefox/Profiles/x.default-release";

fn pc_with_browsers() -> Pc {
    let pc = Pc::new();
    for name in [
        "Local State",
        "Default/Preferences",
        "Default/Login Data",
        "Default/Bookmarks",
        "Default/History",
        "Default/History-journal",
        "Default/Network/Cookies",
        "Default/Network/Cookies-journal",
        "Default/Cache/Cache_Data/f_000001",
        "Default/Sessions/Session_1",
        "Crashpad/reports/1.dmp",
    ] {
        write(&pc.local(CHROME).join(name), name.as_bytes());
    }
    for name in [
        "prefs.js",
        "key4.db",
        "logins.json",
        "places.sqlite",
        "cookies.sqlite",
        "cookies.sqlite-wal",
        "minidumps/1.dmp",
        "sessionstore-backups/recovery.jsonlz4",
    ] {
        write(&pc.roaming(FIREFOX).join(name), name.as_bytes());
    }
    write(&pc.local(FIREFOX).join("cache2/entries/AB"), b"cache");
    pc
}

#[test]
fn the_default_clean_takes_only_crash_reports() {
    let pc = pc_with_browsers();
    let before = pc.snapshot();
    let control = Control::unattended();
    let preview = junk::preview(pc.rules(), &pc.guard, &control, in_40_days());
    junk::apply(&preview, &preview.recommended(), &pc.guard, &pc.holding, &control, in_40_days())
        .unwrap();
    let after = pc.snapshot();
    let mut gone: Vec<_> = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .map(|path| path.file_name().unwrap().to_str().unwrap())
        .collect();
    gone.sort();
    assert_eq!(gone, ["1.dmp", "1.dmp"]);
}

#[test]
fn even_everything_ticked_keeps_passwords_and_bookmarks() {
    let pc = pc_with_browsers();
    let control = Control::unattended();
    let preview = junk::preview(pc.rules(), &pc.guard, &control, in_40_days());
    let everything = preview.items().iter().map(|item| item.id).collect();
    let cleaned =
        junk::apply(&preview, &everything, &pc.guard, &pc.holding, &control, in_40_days()).unwrap();
    assert_eq!(cleaned.moved.skipped, []);
    for kept in ["Local State", "Default/Preferences", "Default/Login Data", "Default/Bookmarks"] {
        assert!(pc.local(CHROME).join(kept).is_file(), "{kept}");
    }
    for kept in ["prefs.js", "key4.db", "logins.json", "places.sqlite"] {
        assert!(pc.roaming(FIREFOX).join(kept).is_file(), "{kept}");
    }
    assert!(!pc.local(CHROME).join("Default/Network/Cookies").exists());
    assert!(!pc.roaming(FIREFOX).join("cookies.sqlite").exists());
}

#[test]
fn clearing_cookies_says_it_signs_you_out() {
    let pc = pc_with_browsers();
    let preview = junk::preview(pc.rules(), &pc.guard, &Control::unattended(), in_40_days());
    let cookies: Vec<_> =
        preview.groups().iter().filter(|group| group.rule == "browser-cookies").collect();
    assert_eq!(cookies.len(), 2);
    for group in cookies {
        assert_eq!(group.caution, Some(Caution::SignsYouOut));
        assert!(!group.pre_ticked);
        // The database and its journal are one item, so they can't be split.
        assert_eq!(group.items, 1);
    }
}

#[test]
fn a_database_and_its_journal_move_together_or_not_at_all() {
    let pc = pc_with_browsers();
    let control = Control::unattended();
    let preview = junk::preview(pc.rules(), &pc.guard, &control, in_40_days());
    let chosen = preview.whole_group("browser-cookies:chrome:Default");
    assert_eq!(chosen.len(), 1);
    // The second file changes after the preview.
    write(&pc.local(CHROME).join("Default/Network/Cookies-journal"), b"");
    let cleaned =
        junk::apply(&preview, &chosen, &pc.guard, &pc.holding, &control, in_40_days()).unwrap();
    assert_eq!(cleaned.moved.files, 0);
    assert_eq!(
        fs::read(pc.local(CHROME).join("Default/Network/Cookies")).unwrap(),
        b"Default/Network/Cookies"
    );
}

#[test]
fn restoring_one_file_of_a_set_brings_the_whole_set() {
    let pc = pc_with_browsers();
    let before = pc.snapshot();
    let control = Control::unattended();
    let preview = junk::preview(pc.rules(), &pc.guard, &control, in_40_days());
    let chosen = preview.whole_group("browser-cookies:chrome:Default");
    let batch = junk::apply(&preview, &chosen, &pc.guard, &pc.holding, &control, in_40_days())
        .unwrap()
        .moved
        .batch
        .unwrap();
    pc.holding.restore(batch, Some(&[0].into()), IfTaken::Skip).unwrap();
    assert_eq!(pc.snapshot(), before);
}

#[cfg(windows)]
#[test]
fn an_open_browser_blocks_its_groups() {
    use std::os::windows::fs::OpenOptionsExt;
    let pc = pc_with_browsers();
    let lock = pc.local(CHROME).join("lockfile");
    write(&lock, b"");
    // Chrome opens it like this.
    let _running = fs::OpenOptions::new().write(true).share_mode(0).open(&lock).unwrap();
    let preview = junk::preview(pc.rules(), &pc.guard, &Control::unattended(), in_40_days());
    for group in preview.groups().iter().filter(|group| group.key.contains("chrome")) {
        assert_eq!(group.blocked, Some(hu_cleaner::SkipReason::BrowserRunning));
        assert!(preview.whole_group(&group.key).is_empty());
    }
}

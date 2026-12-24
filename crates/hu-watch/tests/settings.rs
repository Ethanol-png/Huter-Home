//! When a protection that was on is switched off.
#![allow(clippy::unwrap_used)]

use hu_core::{
    ActionGroup, Area, Catalog, Finding, Fix, Module, Risk, Status, UndoRecord, UndoState,
    UndoSupport,
};
use hu_watch::settings::WATCHED;
use hu_watch::{Event, Level, Memory, Watcher};
use time::{Duration, OffsetDateTime};

const START: OffsetDateTime = time::macros::datetime!(2026-12-01 08:00 UTC);
const FIREWALL: &str = "checkup.firewall";

fn minutes(minutes: i64) -> OffsetDateTime {
    START + Duration::minutes(minutes)
}

fn finding(id: &str, status: Status) -> Finding {
    Finding::new(id, Module::Protect, Area::Protection, status, format!("{id}.off").as_str())
}

fn look(watcher: &mut Watcher, id: &str, status: Status, at: i64) -> Vec<Event> {
    watcher.settings(&[finding(id, status)], &[], "1.0", minutes(at))
}

/// A watcher that last saw this protection on, at the start.
fn saw_on(id: &str) -> Watcher {
    let mut watcher = Watcher::default();
    assert_eq!(look(&mut watcher, id, Status::Good, 0), []);
    watcher
}

/// Looks twice, a minute apart, and returns what the second one says.
fn twice(watcher: &mut Watcher, id: &str, status: Status, at: i64) -> Vec<Event> {
    assert_eq!(look(watcher, id, status, at), []);
    look(watcher, id, status, at + 1)
}

#[test]
fn a_protection_that_goes_off_is_said_once_after_a_second_look() {
    let mut watcher = saw_on(FIREWALL);
    let news = twice(&mut watcher, FIREWALL, Status::Attention, 60);
    assert_eq!(news.len(), 1);
    assert_eq!((news[0].level, news[0].pop_up), (Level::Notice, true));
    assert_eq!(news[0].about, "setting:checkup.firewall");
    let words = Catalog::load("en").unwrap().words(&news[0].text);
    assert_eq!(words.title, "The firewall was on and is now off");
    assert!(words.means.starts_with("If you changed this yourself, all is well."));
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Attention, 120), []);
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Urgent, 180), [], "it was already off");
}

#[test]
fn an_urgent_one_is_urgent() {
    let news = twice(&mut saw_on(FIREWALL), FIREWALL, Status::Urgent, 60);
    assert_eq!(news[0].level, Level::Urgent);
}

#[test]
fn two_looks_less_than_a_minute_apart_count_as_one() {
    let mut watcher = saw_on(FIREWALL);
    assert!(!watcher.settings_unconfirmed());
    assert_eq!(look(&mut watcher, FIREWALL, Status::Urgent, 60), []);
    assert!(watcher.settings_unconfirmed() && watcher.settings_due(minutes(60)));
    let soon = minutes(60) + Duration::seconds(30);
    assert_eq!(watcher.settings(&[finding(FIREWALL, Status::Urgent)], &[], "1.0", soon), []);
    assert_eq!(look(&mut watcher, FIREWALL, Status::Urgent, 61).len(), 1);
}

#[test]
fn what_is_back_on_at_the_second_look_is_no_news() {
    let mut watcher = saw_on(FIREWALL);
    assert_eq!(look(&mut watcher, FIREWALL, Status::Urgent, 60), []);
    assert_eq!(look(&mut watcher, FIREWALL, Status::Good, 61), []);
    assert!(!watcher.settings_unconfirmed());
    assert_eq!(look(&mut watcher, FIREWALL, Status::Urgent, 120), [], "a first sight again");
}

#[test]
fn unknown_is_neither_news_nor_remembered() {
    let mut watcher = saw_on(FIREWALL);
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Unknown, 60), []);
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Urgent, 120).len(), 1);
}

#[test]
fn only_a_change_from_on_to_off_is_news() {
    for (before, after) in [
        (Status::Info, Status::Urgent),
        (Status::Attention, Status::Urgent),
        (Status::Good, Status::Info),
        (Status::Urgent, Status::Good),
    ] {
        let mut watcher = Watcher::default();
        look(&mut watcher, FIREWALL, before, 0);
        assert_eq!(twice(&mut watcher, FIREWALL, after, 60), [], "{before:?} to {after:?}");
    }
}

#[test]
fn the_first_look_and_a_new_version_start_silently() {
    let mut watcher = Watcher::default();
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Urgent, 0), []);
    let mut watcher = saw_on(FIREWALL);
    for at in [60, 61] {
        let off = [finding(FIREWALL, Status::Urgent)];
        assert_eq!(watcher.settings(&off, &[], "2.0", minutes(at)), []);
    }
}

#[test]
fn an_old_antivirus_and_other_checks_are_not_watched() {
    let mut watcher = saw_on("checkup.antivirus");
    let mut old = finding("checkup.antivirus", Status::Attention);
    old.text = "checkup.antivirus.other-old".into();
    for at in [60, 61] {
        assert_eq!(watcher.settings(&[old.clone()], &[], "1.0", minutes(at)), []);
    }
    assert_eq!(twice(&mut saw_on("checkup.autoplay"), "checkup.autoplay", Status::Urgent, 60), []);
}

#[test]
fn every_watched_name_is_a_check() {
    let probe: std::sync::Arc<dyn hu_sysinfo::Probe> =
        std::sync::Arc::new(hu_sysinfo::probe::fake::Fake::default());
    let checks = hu_checkup::checks(&probe, None);
    for (id, _) in WATCHED {
        assert!(checks.iter().any(|check| check.id() == id), "{id}");
    }
}

fn undone(finding_id: &str, at: i64) -> UndoRecord {
    let fix = Fix::new("firewall.turn-on", ActionGroup::Settings, Risk::Low, UndoSupport::Full);
    let null = serde_json::Value::Null;
    let mut record = UndoRecord::new("1", &fix, finding_id, "x", null.clone(), null);
    record.undo = UndoState::Undone { at: minutes(at) };
    record
}

/// What is said when the firewall goes off, with this history.
fn with_history(history: &[UndoRecord]) -> usize {
    let mut watcher = saw_on(FIREWALL);
    let off = [finding(FIREWALL, Status::Urgent)];
    watcher.settings(&off, history, "1.0", minutes(60));
    let news = watcher.settings(&off, history, "1.0", minutes(61));
    // Either way it is remembered as off, and not said later.
    assert_eq!(twice(&mut watcher, FIREWALL, Status::Urgent, 120), []);
    news.len()
}

#[test]
fn what_the_person_took_back_in_hueter_is_accepted() {
    assert_eq!(with_history(&[undone(FIREWALL, 30)]), 0);
    assert_eq!(with_history(&[undone("checkup.firewall.off", 30)]), 0);
    assert_eq!(with_history(&[]), 1, "no history, or none that could be read");
    assert_eq!(with_history(&[undone(FIREWALL, -30)]), 1, "taken back before it was on");
    assert_eq!(with_history(&[undone("checkup.firewall-x", 30)]), 1);
    let mut not_undone = undone(FIREWALL, 30);
    not_undone.undo = UndoState::Available;
    assert_eq!(with_history(&[not_undone]), 1);
}

#[test]
fn only_one_pop_up_a_day_unless_urgent() {
    let ids = ["checkup.firewall", "checkup.smartscreen", "checkup.uac"];
    let all = |statuses: [Status; 3]| -> Vec<Finding> {
        ids.iter().zip(statuses).map(|(id, status)| finding(id, status)).collect()
    };
    let mut watcher = Watcher::default();
    watcher.settings(&all([Status::Good; 3]), &[], "1.0", START);
    let off = all([Status::Attention, Status::Attention, Status::Urgent]);
    watcher.settings(&off, &[], "1.0", minutes(60));
    let news = watcher.settings(&off, &[], "1.0", minutes(61));
    let told: Vec<_> = news.iter().map(|event| (event.level, event.pop_up)).collect();
    assert_eq!(told, [(Level::Urgent, true), (Level::Notice, true), (Level::Notice, false)]);
}

#[test]
fn a_muted_setting_is_only_written_down() {
    let mut watcher = saw_on(FIREWALL);
    watcher.mute("setting:checkup.firewall");
    let news = twice(&mut watcher, FIREWALL, Status::Urgent, 60);
    assert_eq!((news[0].level, news[0].pop_up), (Level::Record, false));
}

#[test]
fn the_look_is_due_about_hourly() {
    let watcher = saw_on(FIREWALL);
    assert!(Watcher::default().settings_due(START));
    assert!(!watcher.settings_due(minutes(59)));
    assert!(watcher.settings_due(minutes(60)));
    assert!(watcher.settings_due(minutes(-5)), "a clock that was set back");
}

#[test]
fn the_memory_is_kept_and_an_old_one_still_loads() {
    let old: Memory = serde_json::from_str(r#"{"muted":["tool:x"],"last_notice":null}"#).unwrap();
    let mut watcher = Watcher::new(old);
    assert_eq!(watcher.muted(), 1);
    look(&mut watcher, FIREWALL, Status::Good, 0);
    let saved = serde_json::to_vec(&watcher.memory).unwrap();
    let mut again = Watcher::new(serde_json::from_slice(&saved).unwrap());
    assert_eq!(again.memory, watcher.memory);
    assert_eq!(twice(&mut again, FIREWALL, Status::Urgent, 60).len(), 1);
    again.forget_settings();
    assert_eq!(twice(&mut again, FIREWALL, Status::Urgent, 120), []);
}

#[test]
fn one_that_counts_as_only_worth_knowing_is_still_news_when_it_goes_off() {
    let shield = "checkup.ransomware-shield";
    let news = twice(&mut saw_on(shield), shield, Status::Info, 60);
    assert_eq!((news.len(), news[0].level), (1, Level::Notice));
}

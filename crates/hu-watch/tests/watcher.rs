//! What a person is told, and how often.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use hu_core::Catalog;
use hu_sysinfo::Hive;
use hu_sysinfo::probe::fake::{Fake, row};
use hu_sysinfo::probe::{ReadError, Row, Value};
use hu_sysinfo::startup::{Folders, list};
use hu_watch::look::{Look, look};
use hu_watch::service::FailedSignIns;
use hu_watch::signature::Signature;
use hu_watch::{Event, Judge, Level, Watcher};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const CAMERA: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam";
const START: OffsetDateTime = time::macros::datetime!(2026-12-01 08:00 UTC);

fn seen(pc: &Fake) -> Look {
    look(pc, || list(pc, &Folders::default()))
}

fn judge(signature: &dyn Fn(&Path) -> Signature) -> Judge<'_> {
    Judge { is_file: &|_| true, signature, cores: 4 }
}

fn unsigned(_: &Path) -> Signature {
    Signature::Missing
}

/// Compares the PC before with the PC after.
fn news(before: Fake, after: Fake) -> Vec<Event> {
    let mut watcher = Watcher::default();
    assert_eq!(watcher.compare(&seen(&before), &judge(&unsigned), START), []);
    watcher.compare(&seen(&after), &judge(&unsigned), START + Duration::minutes(1))
}

/// The title a person reads.
fn title(event: &Event) -> String {
    Catalog::load("en").unwrap().words(&event.text).title
}

fn programs(list: &[(u32, &str, i64)]) -> Vec<Row> {
    list.iter()
        .map(|(id, path, used)| {
            row([
                ("ProcessId", (*id).into()),
                ("ExecutablePath", (*path).into()),
                ("KernelModeTime", Value::Number(0)),
                ("UserModeTime", Value::Number(*used)),
            ])
        })
        .collect()
}

fn with_programs(list: &[(u32, &str, i64)]) -> Fake {
    Fake::default().class("Win32_Process", Ok(programs(list)))
}

fn with_admins(names: &[&str]) -> Fake {
    let member = |name: &&str| {
        let account = format!(r#"\\PC\root\cimv2:Win32_UserAccount.Domain="PC",Name="{name}""#);
        row([("PartComponent", account.as_str().into())])
    };
    Fake::default()
        .class("Win32_Group", Ok(vec![row([("Domain", "PC".into()), ("Name", "Admins".into())])]))
        .class("Win32_GroupUser", Ok(names.iter().map(member).collect()))
}

#[test]
fn a_new_startup_item_is_noticed() {
    let after = Fake::default().set(Hive::CurrentUser, RUN, "Updater", r"C:\Temp\updater.exe -s");
    let news = news(Fake::default(), after);
    assert_eq!(news.len(), 1);
    assert_eq!(title(&news[0]), "Updater now starts with Windows");
    assert_eq!((news[0].level, news[0].pop_up), (Level::Notice, true));
}

#[test]
fn signed_programs_start_without_a_pop_up_but_script_programs_do_not() {
    let signed = |_: &Path| Signature::Valid;
    for (command, level) in [
        (r#""C:\Apps\Music\music.exe" --hidden"#, Level::Record),
        (r#""C:\Windows\System32\WScript.exe" C:\Users\sam\x.js"#, Level::Notice),
    ] {
        let mut watcher = Watcher::default();
        watcher.compare(&seen(&Fake::default()), &judge(&signed), START);
        let after = Fake::default().set(Hive::CurrentUser, RUN, "New", command);
        let news = watcher.compare(&seen(&after), &judge(&signed), START);
        assert_eq!(news[0].level, level, "{command}");
    }
}

#[test]
fn a_new_administrator_is_urgent() {
    let news = news(with_admins(&["sam"]), with_admins(&["sam", "helper"]));
    assert_eq!(title(&news[0]), "The account helper can now change everything on this PC");
    assert_eq!((news.len(), news[0].level), (1, Level::Urgent));
}

#[test]
fn a_new_remote_tool_is_urgent_whether_it_runs_or_is_installed() {
    let runs = news(
        with_programs(&[(4, r"C:\Windows\explorer.exe", 0)]),
        with_programs(&[(4, r"C:\Windows\explorer.exe", 0), (9, r"C:\Dl\AnyDesk.exe", 0)]),
    );
    assert_eq!(title(&runs[0]), "AnyDesk can let someone else control this PC");
    assert_eq!((runs.len(), runs[0].level), (1, Level::Urgent));

    let app = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{1}";
    let installed = news(
        with_programs(&[]),
        with_programs(&[]).set(Hive::LocalMachine, app, "DisplayName", "Hoverwatch"),
    );
    assert_eq!(title(&installed[0]), "Hoverwatch is on this PC and is made to watch people");
}

fn failed_sign_ins(count: usize, address: &str, at: OffsetDateTime) -> Fake {
    let at = at.format(&Rfc3339).unwrap();
    let event = format!(
        "<Event><System><TimeCreated SystemTime='{at}'/></System><EventData>\
         <Data Name='LogonType'>3</Data><Data Name='IpAddress'>{address}</Data>\
         <Data Name='TargetUserName'>sam</Data></EventData></Event>"
    );
    Fake::default().log("Security", Ok(vec![event; count]))
}

#[test]
fn many_failed_sign_ins_from_outside_are_an_attack() {
    let after = failed_sign_ins(12, "203.0.113.7", START);
    let news = news(Fake::default(), after);
    assert_eq!(title(&news[0]), "Someone is trying to guess a password of this PC");
    assert_eq!(news[0].text.params["count"], "12");
    assert_eq!(news[0].text.params["address"], "203.0.113.7");
    assert!(!format!("{news:?}").contains("sam"), "account names stay out");
}

#[test]
fn typing_mistakes_and_old_attacks_are_not() {
    for after in [
        failed_sign_ins(9, "203.0.113.7", START),
        failed_sign_ins(50, "-", START),
        failed_sign_ins(50, "203.0.113.7", START - Duration::hours(1)),
    ] {
        assert_eq!(news(Fake::default(), after), []);
    }
}

#[test]
fn an_attack_is_reported_once_a_day() {
    let mut watcher = Watcher::default();
    let mut alerts = 0;
    for hour in 0..48 {
        let now = START + Duration::hours(hour);
        let pc = failed_sign_ins(20, "203.0.113.7", now);
        alerts += watcher.compare(&seen(&pc), &judge(&unsigned), now).len();
    }
    assert_eq!(alerts, 2);
}

fn camera(app: &str, from: OffsetDateTime) -> Fake {
    let ticks = (from.unix_timestamp() + 11_644_473_600) * 10_000_000;
    let key = format!(r"{CAMERA}\{app}");
    Fake::default().set(Hive::CurrentUser, &key, "LastUsedTimeStart", Value::Number(ticks))
}

#[test]
fn the_first_camera_use_is_news_and_later_ones_go_to_the_timeline() {
    let app = r"NonPackaged\C:#Apps#Chat.exe";
    let mut watcher = Watcher::default();
    let judge = judge(&unsigned);
    // The store is there, but nothing has used the camera yet.
    let nothing = Fake::default().set(Hive::CurrentUser, CAMERA, "Value", "Allow");
    assert_eq!(watcher.compare(&seen(&nothing), &judge, START), []);
    let first = watcher.compare(&seen(&camera(app, START)), &judge, START);
    assert_eq!(title(&first[0]).to_lowercase(), "chat.exe used the camera for the first time");
    assert_eq!(watcher.compare(&seen(&camera(app, START)), &judge, START), []);
    let later = watcher.compare(&seen(&camera(app, START + Duration::hours(2))), &judge, START);
    assert_eq!((later[0].level, later[0].pop_up), (Level::Record, false));
}

#[test]
fn a_new_usb_drive_is_offered_a_scan_once() {
    let stick = |serial: &str| {
        let drive = row([("DeviceID", "E:".into()), ("VolumeSerialNumber", serial.into())]);
        Fake::default().class("Win32_LogicalDisk", Ok(vec![drive]))
    };
    let none = || Fake::default().class("Win32_LogicalDisk", Ok(vec![]));
    let mut watcher = Watcher::default();
    let judge = judge(&unsigned);
    let mut look = |pc: Fake| watcher.compare(&seen(&pc), &judge, START);
    assert_eq!(look(none()), []);
    assert_eq!(title(&look(stick("A1"))[0]), "New USB drive: E:");
    assert_eq!(look(none()), []);
    assert_eq!(look(stick("A1")), []);
    assert_eq!(look(stick("B2")).len(), 1);
}

#[test]
fn only_an_unsigned_program_that_stays_busy_is_a_possible_miner() {
    let run = |share: i64, signature: Signature| {
        let mut watcher = Watcher::default();
        let signature = |_: &Path| signature;
        let judge = judge(&signature);
        let mut news = Vec::new();
        for minute in 0..60 {
            // `share` percent of four cores.
            let used = minute * 60 * 4 * share * 100_000;
            let pc = with_programs(&[(7, r"C:\Temp\x.exe", used)]);
            let now = START + Duration::minutes(minute);
            news.extend(watcher.compare(&seen(&pc), &judge, now));
        }
        news
    };
    let news = run(90, Signature::Missing);
    assert_eq!(news.len(), 1);
    assert_eq!(title(&news[0]), "x.exe has kept this PC very busy for 20 minutes");
    assert_eq!(run(90, Signature::Valid), []);
    assert_eq!(run(90, Signature::Unknown), []);
    assert_eq!(run(10, Signature::Missing), []);
}

#[test]
fn what_cannot_be_read_is_not_taken_for_gone() {
    let mut watcher = Watcher::default();
    let judge = judge(&unsigned);
    let pc = || Fake::default().set(Hive::CurrentUser, RUN, "Chat", r"C:\Chat.exe");
    watcher.compare(&seen(&pc()), &judge, START);
    let denied = Fake::default().deny(Hive::CurrentUser, RUN, ReadError::Denied);
    assert_eq!(watcher.compare(&seen(&denied), &judge, START), []);
    assert_eq!(watcher.compare(&seen(&pc()), &judge, START), [], "it was there all the time");
}

#[test]
fn changes_made_while_the_app_was_closed_are_noticed() {
    let mut watcher = Watcher::default();
    watcher.compare(&seen(&with_admins(&["sam"])), &judge(&unsigned), START);
    let saved = serde_json::to_string(&watcher.memory).unwrap();
    let mut watcher = Watcher::new(serde_json::from_str(&saved).unwrap());
    let later = seen(&with_admins(&["sam", "eve"]));
    assert_eq!(watcher.compare(&later, &judge(&unsigned), START).len(), 1);
}

#[test]
fn muted_things_go_to_the_timeline_only() {
    let mut watcher = Watcher::default();
    watcher.mute("tool:AnyDesk");
    watcher.compare(&seen(&with_programs(&[])), &judge(&unsigned), START);
    let after = with_programs(&[(9, r"C:\Dl\AnyDesk.exe", 0)]);
    let news = watcher.compare(&seen(&after), &judge(&unsigned), START);
    assert_eq!((news[0].level, news[0].pop_up), (Level::Record, false));
}

/// The promise: at most one pop-up a day that isn't urgent.
#[test]
fn three_busy_days_bring_at_most_one_quiet_pop_up_a_day() {
    let mut watcher = Watcher::default();
    let mut pc = Fake::default();
    let mut pop_ups = Vec::new();
    let mut noticed = 0;
    for minute in 0..3 * 24 * 60 {
        let now = START + Duration::minutes(minute);
        // Something new every 20 minutes, all of it worth a notice.
        if minute % 20 == 19 {
            pc = pc.set(Hive::CurrentUser, RUN, &format!("App {minute}"), r"C:\Apps\new.exe");
        }
        let news = watcher.compare(&seen(&pc), &judge(&unsigned), now);
        noticed += news.len();
        pop_ups.extend(news.into_iter().filter(|event| event.pop_up).map(|event| event.at));
    }
    assert_eq!(noticed, 3 * 24 * 3, "everything is in the timeline");
    assert_eq!(pop_ups.len(), 3);
    assert!(pop_ups.windows(2).all(|pair| pair[1] - pair[0] >= Duration::days(1)));
}

#[test]
fn an_urgent_alert_is_never_held_back_by_the_budget() {
    let mut watcher = Watcher::default();
    let judge = judge(&unsigned);
    watcher.compare(&seen(&with_admins(&["sam"])), &judge, START);
    let first = watcher.event("x".into(), Level::Notice, "watch.busy".into(), START).unwrap();
    let second = watcher.event("y".into(), Level::Notice, "watch.busy".into(), START).unwrap();
    assert!(first.pop_up && !second.pop_up);
    let news = watcher.compare(&seen(&with_admins(&["sam", "eve"])), &judge, START);
    assert!(news[0].pop_up);
}

#[test]
fn the_service_hands_out_times_and_addresses_of_failed_sign_ins() {
    use hu_fix::Look as _;
    let event = |kind: &str, address: &str| {
        format!(
            "<Event><System><TimeCreated SystemTime='2026-01-02T03:04:05Z'/></System><EventData>\
             <Data Name='TargetUserName'>sam</Data><Data Name='LogonType'>{kind}</Data>\
             <Data Name='IpAddress'>{address}</Data></EventData></Event>"
        )
    };
    let pc = Fake::default().log("Security", Ok(vec![event("10", "203.0.113.7"), event("2", "-")]));
    let found = FailedSignIns(Arc::new(pc)).look(&()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].address, "203.0.113.7");
    assert_eq!(found[0].sign_in().unwrap().at.unix_timestamp(), found[0].at);
    assert!(!serde_json::to_string(&found).unwrap().contains("sam"));

    let locked = FailedSignIns(Arc::new(Fake::default()));
    assert!(locked.look(&()).is_err(), "a log that can't be read is not an empty one");
}

#[test]
fn during_a_game_or_presentation_only_urgent_things_pop_up() {
    let mut watcher = Watcher::default();
    let event = |watcher: &mut Watcher, about: &str, level| {
        watcher.event(about.into(), level, "watch.busy".into(), START).unwrap()
    };
    watcher.set_quiet(true);
    let notice = event(&mut watcher, "x", Level::Notice);
    assert_eq!((notice.level, notice.pop_up), (Level::Notice, false));
    assert!(event(&mut watcher, "y", Level::Urgent).pop_up);
    // The quiet one did not use up the day's pop-up.
    watcher.set_quiet(false);
    assert!(event(&mut watcher, "z", Level::Notice).pop_up);
    assert!(!event(&mut watcher, "w", Level::Notice).pop_up);
}

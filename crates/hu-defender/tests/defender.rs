//! Every change to Defender, on a pretend one.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use hu_core::{Catalog, UndoState};
use hu_defender::fake::Fake;
use hu_defender::{
    AllowApp, ChangeRule, Defender, OfflineScan, Protection, Rule, Settings, TurnOn,
    UpdateDefinitions, actions,
};
use hu_fix::{Action, Actions, Applied, Approval, Engine, Journal, Problem};
use serde_json::{Value, json};
use tempfile::TempDir;

const APP: &str = r"C:\Program Files\Photos\photos.exe";

fn everything() -> Vec<(&'static str, Value)> {
    let mut all: Vec<_> =
        Protection::ALL.iter().map(|p| (TurnOn::NAME, json!({ "protection": p }))).collect();
    all.extend(Rule::ALL.iter().map(|r| (ChangeRule::NAME, json!({ "rule": r }))));
    all.push((AllowApp::NAME, json!({ "path": APP })));
    all.push((UpdateDefinitions::NAME, Value::Null));
    all
}

/// Everything off, and one rule set to "only write it down".
fn all_off() -> Settings {
    Settings {
        in_use: true,
        definitions_age: 9,
        rules: [(Rule::UsbPrograms.id().to_owned(), 2)].into(),
        ..Settings::default()
    }
}

struct Bench {
    defender: Arc<Fake>,
    engine: Engine,
    _folder: TempDir,
}

impl Bench {
    fn new(settings: Settings) -> Self {
        let defender = Arc::new(Fake::new(settings));
        let folder = TempDir::new().unwrap();
        let engine = Engine::new(list(&defender), Journal::open(folder.path()).unwrap());
        Self { defender, engine, _folder: folder }
    }
}

fn list(defender: &Arc<Fake>) -> Actions {
    let defender: Arc<dyn Defender> = defender.clone();
    actions(&defender)
}

#[test]
fn every_change_works_and_goes_back_unless_it_says_it_cant() {
    for (name, params) in everything() {
        let bench = Bench::new(all_off());
        let Applied::Changed(record) = bench.engine.apply(name, &params, "").unwrap() else {
            panic!("{name} {params} had nothing to do");
        };
        assert_ne!(*bench.defender.now(), all_off(), "{name} {params}");
        if matches!(record.undo, UndoState::NotPossible { .. }) {
            assert_eq!(bench.engine.undo(&record.id, true), Err(Problem::TooLate));
            assert_ne!(*bench.defender.now(), all_off());
        } else {
            bench.engine.undo(&record.id, false).unwrap();
            assert_eq!(*bench.defender.now(), all_off(), "{name} {params}");
        }
    }
}

/// How much protection is on. No change may lower any of it.
fn strength(settings: &Settings) -> Vec<bool> {
    let mut on = vec![
        settings.real_time,
        settings.cloud != 0,
        settings.unwanted_apps == 1,
        settings.network_protection == 1,
        settings.ransomware_shield == 1,
    ];
    on.extend(Rule::ALL.iter().map(|rule| settings.rules.get(rule.id()) == Some(&1)));
    on
}

#[test]
fn no_change_turns_protection_off() {
    let all_on = Settings {
        real_time: true,
        cloud: 2,
        unwanted_apps: 1,
        network_protection: 1,
        ransomware_shield: 1,
        rules: Rule::ALL.iter().map(|rule| (rule.id().to_owned(), 1)).collect(),
        ..all_off()
    };
    for start in [all_off(), all_on, Fake::default().now().clone()] {
        for (name, params) in everything() {
            let bench = Bench::new(start.clone());
            let before = strength(&bench.defender.now());
            bench.engine.apply(name, &params, "").unwrap();
            let after = strength(&bench.defender.now());
            assert!(
                before.iter().zip(&after).all(|(before, after)| after >= before),
                "{name} {params}"
            );
        }
    }
}

#[test]
fn undo_never_switches_the_antivirus_off() {
    let bench = Bench::new(all_off());
    let params = json!({ "protection": Protection::RealTime });
    let Ok(Applied::Changed(record)) = bench.engine.apply(TurnOn::NAME, &params, "") else {
        panic!("nothing to do");
    };
    assert!(bench.engine.undo(&record.id, true).is_err());
    assert!(bench.defender.now().real_time);
}

#[test]
fn another_antivirus_is_left_alone() {
    let settings = Settings { in_use: false, ..all_off() };
    let bench = Bench::new(settings.clone());
    for (name, params) in everything() {
        assert_eq!(bench.engine.apply(name, &params, ""), Err(Problem::Unsupported));
    }
    assert_eq!(*bench.defender.now(), settings);
}

#[test]
fn an_update_that_cannot_be_fetched_says_what_to_do_without_a_number() {
    let bench = Bench::new(all_off());
    bench.defender.go_offline();

    let Err(Problem::Failed { detail }) =
        bench.engine.apply(UpdateDefinitions::NAME, &Value::Null, "")
    else {
        panic!("it went through");
    };

    assert!(detail.contains("connected to the internet"), "{detail}");
    assert!(!detail.contains("0x") && !detail.contains("HRESULT"), "{detail}");
    assert_eq!(bench.defender.now().definitions_age, 9);
    assert!(bench.engine.history().unwrap().is_empty());
}

#[test]
fn what_opens_something_needs_approval() {
    let actions = list(&Arc::new(Fake::default()));
    for (name, params) in everything() {
        let expected = match name {
            AllowApp::NAME => Approval::Always,
            UpdateDefinitions::NAME => Approval::Never,
            _ => Approval::ToUndo,
        };
        assert_eq!(actions.about(name, &params).unwrap().approval, expected, "{name}");
    }
}

#[test]
fn there_is_no_way_to_ask_for_less() {
    let bench = Bench::new(Fake::default().now().clone());
    for (name, params) in [
        ("defender.turn-off", json!({ "protection": "real-time" })),
        ("defender.add-exclusion", json!({ "path": "C:\\" })),
        (TurnOn::NAME, json!({ "protection": "real-time", "value": 0 })),
        (TurnOn::NAME, json!({ "protection": "exclusions" })),
        (ChangeRule::NAME, json!({ "rule": "usb-programs", "action": 0 })),
        (AllowApp::NAME, json!({ "path": "C:\\*" })),
    ] {
        assert!(matches!(bench.engine.apply(name, &params, ""), Err(Problem::BadRequest { .. })));
    }
    assert_eq!(*bench.defender.now(), *Fake::default().now());
}

#[test]
fn the_overview_shows_every_protection_and_rule() {
    let bench = Bench::new(Settings { unwanted_apps: 2, ransomware_shield: 1, ..all_off() });
    let state = bench.engine.actions().look("defender.overview", &Value::Null).unwrap();
    assert_eq!(state["protections"].as_array().unwrap().len(), Protection::ALL.len());
    assert_eq!(state["rules"].as_array().unwrap().len(), Rule::ALL.len());
    let on: Vec<_> = state["protections"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["on"] == true)
        .map(|p| p["protection"].as_str().unwrap())
        .collect();
    assert_eq!(on, ["ransomware-shield"], "only written down doesn't count as on");
}

#[test]
fn everything_has_words() {
    let catalog = Catalog::load("en").unwrap();
    let actions = list(&Arc::new(Fake::default()));
    for (name, params) in everything() {
        let done = actions.about(name, &params).unwrap().done;
        assert!(catalog.contains(&done.id), "{}", done.id);
    }
    let named = |kind: &str, value: Value| format!("defender.{kind}.{}", value.as_str().unwrap());
    for protection in Protection::ALL {
        let id = named("protection", json!(protection));
        assert!(catalog.contains(&id), "{id}");
    }
    for rule in Rule::ALL {
        let id = named("rule", json!(rule));
        assert!(catalog.contains(&id), "{id}");
    }
}

#[test]
fn an_offline_scan_is_asked_for_each_time_and_cant_be_taken_back() {
    let bench = Bench::new(all_off());
    let about = list(&bench.defender).about(OfflineScan::NAME, &Value::Null).unwrap();
    assert_eq!(about.approval, Approval::Always);
    assert!(Catalog::load("en").unwrap().contains(&about.done.id));
    for times in 1..=2 {
        let Ok(Applied::Changed(record)) = bench.engine.apply(OfflineScan::NAME, &Value::Null, "")
        else {
            panic!("Windows wasn't asked");
        };
        assert_eq!(bench.defender.offline_scans(), times);
        assert_eq!(bench.engine.undo(&record.id, true), Err(Problem::TooLate));
    }
    assert_eq!(*bench.defender.now(), all_off());
}

#[test]
fn another_antivirus_is_not_asked_to_scan_offline() {
    let bench = Bench::new(Settings { in_use: false, ..all_off() });
    let answer = bench.engine.apply(OfflineScan::NAME, &Value::Null, "");
    assert_eq!(answer, Err(Problem::Unsupported));
    assert_eq!(bench.defender.offline_scans(), 0);
}

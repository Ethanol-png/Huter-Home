//! Every action through the real engine, on a pretend PC.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use hu_core::Catalog;
use hu_firewall::fake::{FakePc, State};
use hu_firewall::{
    Direction, Kind, Network, Pc, Profiles, Rule, Verdict, actions, own_rules, remove_own_rules,
};
use hu_fix::{Applied, Approval, Engine, Journal, Problem};
use serde_json::{Value, json};
use tempfile::TempDir;

const HOME: &str = "0f3a1b2c-0000-4000-8000-00000000000a";
const HOTEL: &str = "0f3a1b2c-0000-4000-8000-00000000000b";

fn foreign_rule() -> Rule {
    Rule {
        name: "Core Networking".to_owned(),
        description: String::new(),
        verdict: Verdict::LetIn,
        direction: Direction::In,
        app: None,
        addresses: String::new(),
        private_only: false,
    }
}

struct Desk {
    pc: Arc<FakePc>,
    engine: Engine,
    _folder: TempDir,
}

fn desk() -> Desk {
    let network = |id: &str, name: &str| Network {
        id: id.to_owned(),
        name: name.to_owned(),
        kind: Kind::Private,
    };
    let pc = Arc::new(FakePc::new(State {
        rules: vec![foreign_rule()],
        networks: vec![(network(HOME, "Home"), false), (network(HOTEL, "Hotel"), true)],
        ..State::default()
    }));
    let folder = TempDir::new().unwrap();
    let as_pc: Arc<dyn Pc> = pc.clone();
    let engine = Engine::new(actions(&as_pc), Journal::open(folder.path()).unwrap());
    Desk { pc, engine, _folder: folder }
}

fn change(engine: &Engine, name: &str, params: &Value) -> String {
    let Applied::Changed(record) = engine.apply(name, params, "").unwrap() else {
        panic!("{name} had nothing to do")
    };
    let words = Catalog::load("en").unwrap();
    assert!(words.contains(&record.text.id), "{} has no words", record.text.id);
    record.id
}

#[test]
fn every_change_goes_there_and_back_and_touches_no_other_rule() {
    let desk = desk();
    let before = desk.pc.state().clone();
    for (name, params) in [
        ("firewall.block", json!({"kind": "app", "path": r"C:\Games\chess.exe"})),
        ("firewall.block", json!({"kind": "country", "country": "NL"})),
        ("firewall.block", json!({"kind": "addresses", "name": "Ads", "addresses": ["192.0.2.1"]})),
        ("firewall.let-in", json!({"path": r"C:\Games\chess.exe"})),
        ("firewall.lock-down", Value::Null),
        ("network.set-kind", json!({"network": HOTEL, "kind": "public"})),
        ("travel.turn-on", json!({"networks": [HOTEL]})),
    ] {
        let id = change(&desk.engine, name, &params);
        assert_ne!(*desk.pc.state(), before, "{name}");
        assert_eq!(desk.pc.state().rules[0], foreign_rule(), "{name}");
        assert_eq!(desk.engine.apply(name, &params, "").unwrap(), Applied::AlreadyDone);
        desk.engine.undo(&id, false).unwrap();
        assert_eq!(*desk.pc.state(), before, "{name}");
    }
}

#[test]
fn a_rule_can_be_removed_and_brought_back() {
    let desk = desk();
    let block = json!({"kind": "app", "path": r"C:\Games\chess.exe"});
    change(&desk.engine, "firewall.block", &block);
    let blocked = desk.pc.state().clone();
    let own = own_rules(&desk.pc.rules().unwrap());
    assert_eq!(own[0].label, "chess.exe");
    let id = change(&desk.engine, "firewall.remove-rule", &json!({"key": own[0].key}));
    assert_eq!(desk.pc.state().rules, [foreign_rule()]);
    desk.engine.undo(&id, false).unwrap();
    assert_eq!(*desk.pc.state(), blocked);
    remove_own_rules(&*desk.pc).unwrap();
    assert_eq!(desk.pc.state().rules, [foreign_rule()]);
}

#[test]
fn travel_mode_can_end_at_home() {
    let desk = desk();
    let id = change(&desk.engine, "travel.turn-on", &json!({"networks": [HOTEL]}));
    {
        let mut state = desk.pc.state();
        assert_eq!(state.refuses_all, Profiles { public: true, ..Profiles::default() });
        assert_eq!(state.networks[1].0.kind, Kind::Public);
        assert_eq!(state.networks[0].0.kind, Kind::Private, "home stays as it is");
        // Back home.
        state.networks[0].1 = true;
        state.networks[1].1 = false;
    }
    desk.engine.undo(&id, false).unwrap();
    assert_eq!(desk.pc.state().refuses_all, Profiles::default());
    assert_eq!(desk.pc.state().networks[1].0.kind, Kind::Private);
}

#[test]
fn an_employers_network_is_left_alone() {
    let desk = desk();
    desk.pc.state().networks[1].0.kind = Kind::Work;
    let result =
        desk.engine.apply("network.set-kind", &json!({"network": HOTEL, "kind": "public"}), "");
    assert_eq!(result, Err(Problem::Managed));
    change(&desk.engine, "travel.turn-on", &json!({"networks": [HOTEL]}));
    assert_eq!(desk.pc.state().networks[1].0.kind, Kind::Work);
}

#[test]
fn only_changes_that_close_something_skip_the_question() {
    let desk = desk();
    let approval =
        |name: &str, params: Value| desk.engine.actions().about(name, &params).unwrap().approval;
    for (name, params) in [
        ("firewall.block", json!({"kind": "app", "path": r"C:\Other AV\guard.exe"})),
        ("firewall.let-in", json!({"path": r"C:\Games\chess.exe"})),
        ("firewall.remove-rule", json!({"key": "block-app-0"})),
        ("network.set-kind", json!({"network": HOTEL, "kind": "private"})),
    ] {
        assert_eq!(approval(name, params), Approval::Always, "{name}");
    }
    for (name, params) in [
        ("firewall.lock-down", Value::Null),
        ("network.set-kind", json!({"network": HOTEL, "kind": "public"})),
        ("travel.turn-on", json!({"networks": []})),
    ] {
        assert_eq!(approval(name, params), Approval::ToUndo, "{name}");
    }
}

#[test]
fn nonsense_is_refused_before_anything_is_read() {
    let desk = desk();
    for (name, params) in [
        ("firewall.block", json!({"kind": "app", "path": r"C:\Windows\System32\svchost.exe"})),
        ("firewall.block", json!({"kind": "everything"})),
        ("firewall.let-in", json!({"path": r"C:\a.exe", "extra": 1})),
        ("firewall.remove-rule", json!({"key": "a/1] [b"})),
        ("network.set-kind", json!({"network": "x", "kind": "public"})),
        ("network.set-kind", json!({"network": HOTEL, "kind": "work"})),
        ("travel.turn-on", json!({"networks": ["{}"]})),
    ] {
        let result = desk.engine.apply(name, &params, "");
        assert!(matches!(result, Err(Problem::BadRequest { .. })), "{name} {params}: {result:?}");
    }
    assert!(desk.engine.history().unwrap().is_empty());
}

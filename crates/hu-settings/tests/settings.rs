//! Every setting on a pretend PC.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use hu_core::Catalog;
use hu_fix::{Action, Actions, Applied, Approval, Engine, Journal, Problem};
use hu_settings::fake::{Fake, Settings};
use hu_settings::{
    ChangeMySetting, ChangeSetting, Data, Feature, Firewall, Hive, MySetting, Place, Setting,
    TurnOffOldSharing, TurnOnFirewall, TurnOnUpdates, Windows, actions,
};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Every fix in this crate, as a check would offer it.
fn everything() -> Vec<(&'static str, Value)> {
    let mut all = vec![
        (TurnOnFirewall::NAME, Value::Null),
        (TurnOnUpdates::NAME, Value::Null),
        (TurnOffOldSharing::NAME, Value::Null),
    ];
    all.extend(Setting::ALL.iter().map(|s| (ChangeSetting::NAME, json!({ "setting": s }))));
    all.extend(MySetting::ALL.iter().map(|s| (ChangeMySetting::NAME, json!({ "setting": s }))));
    all
}

const UAC: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
const TERMINAL: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
const UPDATE: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

const fn pc(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::LocalMachine, key, name }
}
const fn mine(key: &'static str, name: &'static str) -> Place {
    Place { hive: Hive::CurrentUser, key, name }
}

/// A PC on which everything is on its unsafe side.
fn unsafe_settings() -> Settings {
    let number = Data::Number;
    let text = |text: &str| Data::Text(text.to_owned());
    let explorer = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
    let telemetry = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";
    let rdp = r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
    let blocklist = r"SYSTEM\CurrentControlSet\Control\CI\Config";
    let autoplay = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
    let ads = r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
    Settings {
        values: [
            (pc(explorer, "SmartScreenEnabled"), text("Off")),
            (pc(UAC, "EnableLUA"), number(0)),
            (pc(UAC, "ConsentPromptBehaviorAdmin"), number(0)),
            (pc(UAC, "PromptOnSecureDesktop"), number(0)),
            (pc(TERMINAL, "fDenyTSConnections"), number(0)),
            (pc(rdp, "UserAuthentication"), number(0)),
            (pc(blocklist, "VulnerableDriverBlocklistEnable"), number(0)),
            (pc(telemetry, "AllowTelemetry"), number(3)),
            (pc(UPDATE, "PauseUpdatesExpiryTime"), text("2030-01-01T00:00:00Z")),
            (pc(UPDATE, "PauseQualityUpdatesEndTime"), text("2030-01-01T00:00:00Z")),
            (mine(autoplay, "DisableAutoplay"), number(0)),
            (mine(ads, "Enabled"), number(1)),
            (mine(r"Software\Microsoft\Clipboard", "EnableCloudClipboard"), number(1)),
        ]
        .into(),
        firewall: Firewall { public: false, private: true, work: false },
        services: [("wuauserv".to_owned(), 4)].into(),
        features: [("SMB1Protocol".to_owned(), Feature::On)].into(),
    }
}

struct Bench {
    pc: Arc<Fake>,
    engine: Engine,
    _folder: TempDir,
}

impl Bench {
    fn new(settings: Settings) -> Self {
        let pc = Arc::new(Fake::default());
        *pc.settings() = settings;
        let folder = TempDir::new().unwrap();
        let engine = Engine::new(list(&pc), Journal::open(folder.path()).unwrap());
        Self { pc, engine, _folder: folder }
    }
}

fn list(pc: &Arc<Fake>) -> Actions {
    let pc: Arc<dyn Windows> = pc.clone();
    actions(&pc)
}

#[test]
fn every_fix_works_and_can_be_undone() {
    for (name, params) in everything() {
        let bench = Bench::new(unsafe_settings());
        let Applied::Changed(record) = bench.engine.apply(name, &params, "").unwrap() else {
            panic!("{name} {params} had nothing to do");
        };
        assert_ne!(*bench.pc.settings(), unsafe_settings(), "{name} {params}");
        assert_eq!(bench.engine.apply(name, &params, ""), Ok(Applied::AlreadyDone));
        bench.engine.undo(&record.id, false).unwrap();
        assert_eq!(*bench.pc.settings(), unsafe_settings(), "{name} {params}");
    }
}

#[test]
fn a_safe_pc_is_left_alone() {
    let bench = Bench::new(unsafe_settings());
    for (name, params) in everything() {
        bench.engine.apply(name, &params, "").unwrap();
    }
    let safe = bench.pc.settings().clone();
    let bench = Bench::new(safe.clone());
    for (name, params) in everything() {
        assert_eq!(bench.engine.apply(name, &params, ""), Ok(Applied::AlreadyDone));
    }
    assert_eq!(*bench.pc.settings(), safe);
}

/// Each fix alone, on a PC where everything else is safe already. If a fix made
/// anything less safe, one of the others would have something to do afterwards.
#[test]
fn no_fix_undoes_another() {
    let bench = Bench::new(unsafe_settings());
    for (name, params) in everything() {
        bench.engine.apply(name, &params, "").unwrap();
        for (other, with) in everything() {
            bench.engine.apply(other, &with, "").unwrap();
        }
        assert_eq!(bench.engine.is_done(name, &params), Ok(true), "{name} {params}");
    }
    let half_safe = Settings {
        firewall: Firewall { public: true, private: true, work: false },
        ..Settings::default()
    };
    let bench = Bench::new(half_safe);
    bench.engine.apply(TurnOnFirewall::NAME, &Value::Null, "").unwrap();
    assert!(bench.pc.settings().firewall.public);
}

/// Values that are fine but not what Hüter would choose stay as they are.
#[test]
fn a_stricter_choice_is_kept() {
    let strict = pc(UAC, "ConsentPromptBehaviorAdmin");
    let mut settings = unsafe_settings();
    settings.values.insert(strict, Data::Number(2));
    let bench = Bench::new(settings);
    let params = json!({ "setting": Setting::StrongPrompts });
    bench.engine.apply(ChangeSetting::NAME, &params, "").unwrap();
    assert_eq!(bench.pc.settings().values[&strict], Data::Number(2));
    assert_eq!(bench.pc.settings().values[&pc(UAC, "PromptOnSecureDesktop")], Data::Number(1));
}

#[test]
fn a_policy_is_not_fought() {
    let policies = [
        (Setting::SmartScreen, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableSmartScreen"),
        (
            Setting::RemoteDesktopOff,
            r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services",
            "fDenyTSConnections",
        ),
    ];
    for (setting, key, name) in policies {
        let mut settings = unsafe_settings();
        settings.values.insert(pc(key, name), Data::Number(0));
        let bench = Bench::new(settings.clone());
        let params = json!({ "setting": setting });
        assert_eq!(bench.engine.apply(ChangeSetting::NAME, &params, ""), Err(Problem::Managed));
        assert_eq!(*bench.pc.settings(), settings);
    }
}

/// Malware can ask for any of these without a prompt, so none may help it. Going
/// back always needs a yes.
#[test]
fn going_back_always_needs_approval() {
    let actions = list(&Arc::new(Fake::default()));
    for (name, params) in everything() {
        assert_eq!(actions.about(name, &params).unwrap().approval, Approval::ToUndo);
    }
}

#[test]
fn every_fix_has_words_for_the_undo_history() {
    let catalog = Catalog::load("en").unwrap();
    let actions = list(&Arc::new(Fake::default()));
    assert_eq!(actions.names().count(), 5, "add new actions to `everything`");
    for (name, params) in everything() {
        let done = actions.about(name, &params).unwrap().done;
        assert!(catalog.contains(&done.id), "{}", done.id);
    }
}

#[test]
fn only_known_settings_are_accepted() {
    let actions = list(&Arc::new(Fake::default()));
    for params in [
        json!({ "setting": "firewall-off" }),
        json!({ "setting": "smart-screen", "value": 0 }),
        json!({ "setting": "auto-play-off" }),
        Value::Null,
    ] {
        assert!(actions.about(ChangeSetting::NAME, &params).is_err(), "{params}");
    }
}

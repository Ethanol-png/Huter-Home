#![allow(clippy::unwrap_used)] // Helpers here run only in tests.

use std::fs;
use std::sync::Arc;

use hu_fix::{Actions, Applied, Engine, Journal, Problem};
use hu_hijack::actions;
use hu_hijack::store::fake::Fake;
use hu_hijack::store::{Data, Store};
use hu_sysinfo::Hive;
use serde_json::Value;

const CHROME: &str = r"SOFTWARE\Policies\Google\Chrome";
const FORCED: &str = r"SOFTWARE\Policies\Google\Chrome\ExtensionInstallForcelist";
const INTERNET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
const HOSTS: &str = "# mine\r\n127.0.0.1 localhost\r\n203.0.113.9 www.google.com\r\n10.0.0.2 nas";

struct Pc {
    folder: tempfile::TempDir,
    store: Arc<Fake>,
    engine: Engine,
}

fn pc(fill: impl FnOnce(Fake) -> Fake) -> Pc {
    let folder = tempfile::tempdir().unwrap();
    let hosts = folder.path().join("hosts");
    fs::write(&hosts, HOSTS).unwrap();
    let mut fake = fill(Fake::default());
    fake.hosts = hosts;
    let store = Arc::new(fake);
    let shared: Arc<dyn Store> = store.clone();
    let list: Actions = actions(&shared);
    fs::create_dir(folder.path().join("undo")).unwrap();
    let journal = Journal::open(folder.path().join("undo")).unwrap();
    Pc { engine: Engine::new(list, journal), folder, store }
}

impl Pc {
    fn hosts(&self) -> String {
        fs::read_to_string(self.folder.path().join("hosts")).unwrap()
    }
}

fn text(value: &str) -> Data {
    Data::Text(value.to_owned())
}

#[test]
fn a_hijacked_browser_policy_is_removed_and_put_back() {
    let pc = pc(|fake| {
        fake.with(Hive::LocalMachine, CHROME, "HomepageLocation", text("http://bad.example"))
            .with(Hive::LocalMachine, CHROME, "SafeBrowsingProtectionLevel", Data::Number(1))
            .with(Hive::LocalMachine, FORCED, "1", text("aaaa;https://bad.example/crx"))
    });
    let done = pc.engine.apply("hijack.remove-pc", &Value::Null, "scan.browser-hijack").unwrap();
    let Applied::Changed(record) = done else { panic!("nothing was changed") };
    assert_eq!(pc.store.get(Hive::LocalMachine, CHROME, "HomepageLocation"), None);
    assert_eq!(pc.store.get(Hive::LocalMachine, FORCED, "1"), None);
    // Only what the check names is taken.
    let kept = pc.store.get(Hive::LocalMachine, CHROME, "SafeBrowsingProtectionLevel");
    assert_eq!(kept, Some(Data::Number(1)));
    assert_eq!(pc.hosts(), "# mine\r\n127.0.0.1 localhost\r\n10.0.0.2 nas");

    pc.engine.undo(&record.id, false).unwrap();
    let back = pc.store.get(Hive::LocalMachine, CHROME, "HomepageLocation");
    assert_eq!(back, Some(text("http://bad.example")));
    assert_eq!(pc.hosts(), HOSTS);
}

#[test]
fn undo_keeps_what_was_added_to_the_hosts_file_since() {
    let pc = pc(|fake| fake);
    let done = pc.engine.apply("hijack.remove-pc", &Value::Null, "").unwrap();
    let Applied::Changed(record) = done else { panic!("nothing was changed") };
    let added = format!("{}\r\n10.0.0.3 printer\r\n", pc.hosts());
    fs::write(pc.folder.path().join("hosts"), added).unwrap();
    pc.engine.undo(&record.id, false).unwrap();
    assert!(pc.hosts().contains("10.0.0.3 printer"));
    assert!(pc.hosts().contains("203.0.113.9 www.google.com\r\n"));
}

#[test]
fn a_company_pc_keeps_its_policies() {
    let parameters = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters";
    let pc = pc(|fake| {
        fake.with(Hive::LocalMachine, parameters, "Domain", text("corp.example")).with(
            Hive::LocalMachine,
            CHROME,
            "HomepageLocation",
            text("http://intranet.example"),
        )
    });
    let refused = pc.engine.apply("hijack.remove-pc", &Value::Null, "");
    assert_eq!(refused, Err(Problem::Managed));
    assert!(pc.store.get(Hive::LocalMachine, CHROME, "HomepageLocation").is_some());
    assert_eq!(pc.hosts(), HOSTS);
}

#[test]
fn the_proxy_is_switched_off_and_on_again() {
    let pc = pc(|fake| {
        fake.with(Hive::CurrentUser, INTERNET, "ProxyEnable", Data::Number(1))
            .with(Hive::CurrentUser, INTERNET, "ProxyServer", text("203.0.113.5:8080"))
            .with(Hive::CurrentUser, INTERNET, "AutoConfigURL", text("http://bad.example/p.pac"))
    });
    let done = pc.engine.apply("hijack.turn-off-proxy", &Value::Null, "").unwrap();
    let Applied::Changed(record) = done else { panic!("nothing was changed") };
    let get = |name| pc.store.get(Hive::CurrentUser, INTERNET, name);
    assert_eq!(get("ProxyEnable"), Some(Data::Number(0)));
    assert_eq!(get("AutoConfigURL"), None);
    assert!(get("ProxyServer").is_some());
    pc.engine.undo(&record.id, false).unwrap();
    assert_eq!(get("ProxyEnable"), Some(Data::Number(1)));
    assert_eq!(get("AutoConfigURL"), Some(text("http://bad.example/p.pac")));
}

#[test]
fn a_clean_pc_has_nothing_to_remove() {
    let pc = pc(|fake| fake);
    fs::write(pc.folder.path().join("hosts"), "127.0.0.1 localhost\n").unwrap();
    let done = pc.engine.apply("hijack.remove-pc", &Value::Null, "").unwrap();
    assert_eq!(done, Applied::AlreadyDone);
}

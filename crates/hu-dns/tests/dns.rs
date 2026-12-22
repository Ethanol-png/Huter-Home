#![allow(clippy::unwrap_used)]

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;

use hu_core::Catalog;
use hu_dns::fake::Fake;
use hu_dns::{Adapter, Dns, Provider, Servers, actions};
use hu_fix::{Applied, Approval, Engine, Journal, Problem};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Bench {
    dns: Arc<Fake>,
    engine: Engine,
    _folder: TempDir,
}

impl Bench {
    fn new(dns: Fake) -> Self {
        let dns = Arc::new(dns);
        let folder = TempDir::new().unwrap();
        let shared: Arc<dyn Dns> = dns.clone();
        let engine = Engine::new(actions(&shared), Journal::open(folder.path()).unwrap());
        Self { dns, engine, _folder: folder }
    }

    fn switch_to(&self, provider: Provider) -> Result<Applied, Problem> {
        self.engine.apply("dns.use-provider", &json!({ "provider": provider }), "")
    }

    fn overview(&self) -> Value {
        self.engine.actions().look("dns.overview", &Value::Null).unwrap()
    }
}

/// A cable that uses the router, and a Wi-Fi adapter with servers of its own.
fn mixed() -> Vec<Adapter> {
    let servers = |addresses: &[&str]| Servers {
        addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
        encrypted: Vec::new(),
    };
    vec![
        Adapter { id: "cable".into(), v4: servers(&[]), v6: Some(servers(&[])) },
        Adapter { id: "wifi".into(), v4: servers(&["192.168.1.53"]), v6: Some(servers(&[])) },
    ]
}

#[test]
fn every_provider_can_be_chosen_and_undone() {
    for &provider in Provider::ALL {
        for encrypts in [true, false] {
            let bench = Bench::new(Fake::new(mixed()).encrypting(encrypts));
            let Applied::Changed(record) = bench.switch_to(provider).unwrap() else {
                panic!("{provider:?}: nothing to do")
            };
            assert_eq!(bench.overview()["provider"], json!(provider));
            let uses_encryption =
                bench.dns.now().iter().all(|adapter| !adapter.v4.encrypted.is_empty());
            assert_eq!(uses_encryption, encrypts && provider != Provider::Automatic);
            assert_eq!(bench.switch_to(provider), Ok(Applied::AlreadyDone));
            bench.engine.undo(&record.id, false).unwrap();
            assert_eq!(*bench.dns.now(), mixed(), "{provider:?}");
        }
    }
}

#[test]
fn servers_that_hueter_doesnt_know_are_shown() {
    let overview = Bench::new(Fake::new(mixed())).overview();
    assert_eq!(overview["provider"], Value::Null);
    assert_eq!(overview["other_servers"], json!(["192.168.1.53"]));
    let overview = Bench::new(Fake::default()).overview();
    assert_eq!(overview["provider"], "automatic");
}

#[test]
fn an_unplugged_adapter_doesnt_stop_the_undo() {
    let bench = Bench::new(Fake::new(mixed()));
    let Ok(Applied::Changed(record)) = bench.switch_to(Provider::Quad9) else { panic!() };
    bench.dns.now().remove(0);
    bench.engine.undo(&record.id, false).unwrap();
    assert_eq!(*bench.dns.now(), mixed()[1..]);
}

#[test]
fn a_newer_choice_isnt_undone_by_accident() {
    let bench = Bench::new(Fake::new(mixed()));
    let Ok(Applied::Changed(record)) = bench.switch_to(Provider::Quad9) else { panic!() };
    bench.dns.now()[1].v4.addresses = vec!["192.168.1.54".into()];
    assert_eq!(bench.engine.undo(&record.id, false), Err(Problem::ChangedSince));
}

#[test]
fn an_adapter_without_ipv6_gets_the_rest() {
    let servers = Servers::default();
    let only_v4 = vec![Adapter { id: "cable".into(), v4: servers, v6: None }];
    let bench = Bench::new(Fake::new(only_v4.clone()));
    let Ok(Applied::Changed(record)) = bench.switch_to(Provider::Quad9) else { panic!() };
    assert_eq!(bench.dns.now()[0].v4.addresses[0], "9.9.9.9");
    assert_eq!(bench.dns.now()[0].v6, None);
    assert_eq!(bench.switch_to(Provider::Quad9), Ok(Applied::AlreadyDone));
    assert_eq!(bench.overview()["provider"], "quad9");
    bench.engine.undo(&record.id, false).unwrap();
    assert_eq!(*bench.dns.now(), only_v4);
}

#[test]
fn a_pc_without_adapters_is_not_called_done() {
    let bench = Bench::new(Fake::new(Vec::new()));
    assert_eq!(bench.switch_to(Provider::Quad9), Err(Problem::Unsupported));
    assert_eq!(bench.overview()["provider"], Value::Null);
}

/// Malware could ask for a provider that lets it through.
#[test]
fn less_blocking_needs_approval() {
    let bench = Bench::new(Fake::default());
    for &provider in Provider::ALL {
        let params = json!({ "provider": provider });
        let about = bench.engine.actions().about("dns.use-provider", &params).unwrap();
        let expected = match provider {
            Provider::Quad9 | Provider::CloudflareSecurity | Provider::CloudflareFamily => {
                Approval::ToUndo
            }
            Provider::Cloudflare | Provider::Automatic => Approval::Always,
        };
        assert_eq!(about.approval, expected, "{provider:?}");
        assert!(Catalog::load("en").unwrap().contains(&about.done.id));
    }
}

#[test]
fn addresses_are_written_the_way_windows_writes_them() {
    for &provider in Provider::ALL {
        let bench = Bench::new(Fake::default());
        bench.switch_to(provider).unwrap();
        for adapter in bench.dns.now().iter() {
            for address in &adapter.v4.addresses {
                assert_eq!(address.parse::<Ipv4Addr>().unwrap().to_string(), *address);
            }
            for address in adapter.v6.iter().flat_map(|v6| &v6.addresses) {
                assert_eq!(address.parse::<Ipv6Addr>().unwrap().to_string(), *address);
            }
        }
    }
}

#[test]
fn only_known_providers_are_accepted() {
    let bench = Bench::new(Fake::default());
    for params in [
        json!({ "provider": "6.6.6.6" }),
        json!({ "provider": "quad9", "addresses": ["6.6.6.6"] }),
        Value::Null,
    ] {
        assert!(bench.engine.apply("dns.use-provider", &params, "").is_err());
    }
    assert_eq!(bench.overview()["provider"], "automatic");
}

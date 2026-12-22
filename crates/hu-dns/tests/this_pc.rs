//! Switches the real DNS settings to a provider and back. See
//! `crates/hu-settings/tests/this_pc.rs` for how to run it.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use hu_dns::{Provider, actions, this_pc};
use hu_fix::{Applied, Engine, Journal};
use serde_json::json;
use tempfile::TempDir;

#[test]
#[ignore = "changes this PC"]
fn every_provider() {
    let dns = this_pc();
    let folder = TempDir::new().unwrap();
    let engine = Engine::new(actions(&dns), Journal::open(folder.path()).unwrap());
    let before = dns.adapters().unwrap();
    println!("encrypts: {}, {before:#?}", dns.can_encrypt());
    assert!(!before.is_empty());
    for &provider in Provider::ALL {
        let params = json!({ "provider": provider });
        match engine.apply("dns.use-provider", &params, "").unwrap() {
            Applied::AlreadyDone => println!("{provider:?}: was set already"),
            Applied::Changed(record) => {
                assert_ne!(dns.adapters().unwrap(), before);
                engine.undo(&record.id, false).unwrap();
                println!("{provider:?}: set and undone");
            }
        }
        assert_eq!(dns.adapters().unwrap(), before, "{provider:?}");
    }
}

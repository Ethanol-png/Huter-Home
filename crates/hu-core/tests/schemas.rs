//! Keeps the JSON Schemas in `docs/formats` in step with the Rust types.
//!
//! `UPDATE_SCHEMAS=1 cargo test -p hu-core --features bindings` rewrites them.
#![allow(clippy::unwrap_used)]
#![cfg(feature = "bindings")]

use std::path::Path;

use hu_core::{Dashboard, Finding, UndoRecord};
use schemars::{JsonSchema, schema_for};

fn check<T: JsonSchema>(name: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/formats")
        .join(format!("{name}.schema.json"));
    let schema = serde_json::to_string_pretty(&schema_for!(T)).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        std::fs::write(&path, schema).unwrap();
    } else {
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            saved == schema,
            "{name}.schema.json is out of date. Run: UPDATE_SCHEMAS=1 cargo test -p hu-core --features bindings"
        );
    }
}

#[test]
fn finding_schema_is_current() {
    check::<Finding>("finding");
}

#[test]
fn undo_record_schema_is_current() {
    check::<UndoRecord>("undo-record");
}

#[test]
fn dashboard_schema_is_current() {
    check::<Dashboard>("dashboard");
}

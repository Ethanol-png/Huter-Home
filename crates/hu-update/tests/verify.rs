//! Every key here is made when the test runs and thrown away afterwards.
#![allow(clippy::unwrap_used)]

use hu_update::{Installed, Intent, Kind, TrustedKeys, UpdateError, VerifiedManifest, verify};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2027-01-10 12:00 UTC);
const FILE: &[u8] = b"pretend this is an installer";

fn keys() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap()
}

fn sign(pair: &KeyPair, data: &[u8]) -> String {
    minisign::sign(None, &pair.sk, data, None, None).unwrap().into_string()
}

fn manifest() -> Value {
    let hash: String = Sha256::digest(FILE).iter().map(|b| format!("{b:02x}")).collect();
    json!({
        "schema": 1,
        "kind": "app",
        "channel": "stable",
        "version": "1.2.0",
        "published_at": "2027-01-09T00:00:00Z",
        "expires_at": "2027-02-09T00:00:00Z",
        "files": [{ "name": "hueter-setup.exe", "size": FILE.len(), "sha256": hash }],
    })
}

/// Signs `manifest` with a fresh key and checks it as an installed 1.1.0 would.
fn check(manifest: &Value, intent: &Intent) -> Result<VerifiedManifest, UpdateError> {
    let pair = keys();
    let bytes = serde_json::to_vec(manifest).unwrap();
    check_bytes(&bytes, &sign(&pair, &bytes), &pair, intent)
}

fn check_bytes(
    bytes: &[u8],
    signature: &str,
    trusted: &KeyPair,
    intent: &Intent,
) -> Result<VerifiedManifest, UpdateError> {
    let trusted = TrustedKeys::new([trusted.pk.to_base64().as_str()]).unwrap();
    let installed =
        Installed { kind: Kind::App, channel: "stable".into(), version: "1.1.0".parse().unwrap() };
    verify(bytes, signature, &trusted, &installed, intent, NOW)
}

fn with(field: &str, value: Value) -> Value {
    let mut manifest = manifest();
    manifest[field] = value;
    manifest
}

#[test]
fn a_signed_newer_release_is_accepted() {
    let verified = check(&manifest(), &Intent::Update).unwrap();
    assert_eq!(verified.manifest().version.to_string(), "1.2.0");
    verified.check_file("hueter-setup.exe", FILE).unwrap();
}

#[test]
fn post_quantum_signatures_work_too() {
    let pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::SlhDsa).unwrap();
    let mut bytes = serde_json::to_vec(&manifest()).unwrap();
    let signature = sign(&pair, &bytes);
    check_bytes(&bytes, &signature, &pair, &Intent::Update).unwrap();
    bytes[0] ^= 1;
    assert!(matches!(
        check_bytes(&bytes, &signature, &pair, &Intent::Update),
        Err(UpdateError::BadSignature)
    ));
}

#[test]
fn changing_any_byte_of_the_manifest_breaks_the_signature() {
    let pair = keys();
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    let signature = sign(&pair, &bytes);
    check_bytes(&bytes, &signature, &pair, &Intent::Update).unwrap();
    for i in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[i] ^= 1;
        assert!(
            matches!(
                check_bytes(&changed, &signature, &pair, &Intent::Update),
                Err(UpdateError::BadSignature)
            ),
            "byte {i}"
        );
    }
}

#[test]
fn a_cut_off_manifest_or_signature_is_refused() {
    let pair = keys();
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    let signature = sign(&pair, &bytes);
    for (bytes, signature) in [
        (&bytes[..bytes.len() - 1], signature.as_str()),
        (&bytes[..], &signature[..40]),
        (&bytes, ""),
    ] {
        assert!(matches!(
            check_bytes(bytes, signature, &pair, &Intent::Update),
            Err(UpdateError::BadSignature)
        ));
    }
}

#[test]
fn another_key_is_refused() {
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    let signature = sign(&keys(), &bytes);
    assert!(matches!(
        check_bytes(&bytes, &signature, &keys(), &Intent::Update),
        Err(UpdateError::BadSignature)
    ));
}

#[test]
fn without_a_built_in_key_nothing_is_accepted() {
    let pair = keys();
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    let installed =
        Installed { kind: Kind::App, channel: "stable".into(), version: "1.1.0".parse().unwrap() };
    let none = TrustedKeys::new([]).unwrap();
    assert!(matches!(
        verify(&bytes, &sign(&pair, &bytes), &none, &installed, &Intent::Update, NOW),
        Err(UpdateError::NoTrustedKey)
    ));
}

#[test]
fn the_same_or_an_older_version_is_not_an_update() {
    for version in ["1.1.0", "1.0.9", "1.1.0-beta.1"] {
        assert!(
            matches!(
                check(&with("version", version.into()), &Intent::Update),
                Err(UpdateError::NotNewer { .. })
            ),
            "{version}"
        );
    }
}

#[test]
fn going_back_works_only_for_the_version_the_person_picked() {
    let mut old = with("version", "1.0.0".into());
    old["expires_at"] = "2026-01-01T00:00:00Z".into();
    check(&old, &Intent::GoBack("1.0.0".parse().unwrap())).unwrap();
    assert!(matches!(
        check(&old, &Intent::GoBack("1.0.1".parse().unwrap())),
        Err(UpdateError::NotThePickedVersion { .. })
    ));
}

#[test]
fn an_expired_or_future_manifest_is_refused() {
    let at = |t: OffsetDateTime| {
        Value::from(t.format(&time::format_description::well_known::Rfc3339).unwrap())
    };
    assert!(matches!(
        check(&with("expires_at", at(NOW)), &Intent::Update),
        Err(UpdateError::Expired)
    ));
    assert!(matches!(
        check(&with("published_at", at(NOW + Duration::days(2))), &Intent::Update),
        Err(UpdateError::FromTheFuture)
    ));
}

#[test]
fn a_manifest_for_something_else_is_refused() {
    for (field, value) in [("kind", "rules"), ("channel", "nightly")] {
        assert!(matches!(
            check(&with(field, value.into()), &Intent::Update),
            Err(UpdateError::WrongTarget { .. })
        ));
    }
}

#[test]
fn names_that_could_leave_the_folder_are_refused() {
    let hash = "0".repeat(64);
    for name in ["../a.exe", r"..\a.exe", "/a", "C:a", "a/b", "", ".hidden", "a.", "a:stream"] {
        let files = json!([{ "name": name, "size": 1, "sha256": hash }]);
        assert!(
            matches!(check(&with("files", files), &Intent::Update), Err(UpdateError::Malformed(_))),
            "{name:?}"
        );
    }
}

#[test]
fn unclear_file_lists_are_refused() {
    let hash = "0".repeat(64);
    for files in [
        json!([]),
        json!([{ "name": "a", "size": 1, "sha256": hash }, { "name": "A", "size": 1, "sha256": hash }]),
        json!([{ "name": "a", "size": 1, "sha256": "abc" }]),
        json!([{ "name": "a", "size": 1, "sha256": hash, "run": "cmd" }]),
    ] {
        assert!(
            matches!(
                check(&with("files", files.clone()), &Intent::Update),
                Err(UpdateError::Malformed(_))
            ),
            "{files}"
        );
    }
}

#[test]
fn a_changed_longer_shorter_or_unlisted_file_is_refused() {
    let verified = check(&manifest(), &Intent::Update).unwrap();
    let mut changed = FILE.to_vec();
    changed[0] ^= 1;
    let longer = [FILE, b"!"].concat();
    for content in [&changed[..], &longer, &FILE[1..], b""] {
        assert!(matches!(
            verified.check_file("hueter-setup.exe", content),
            Err(UpdateError::WrongFile(_))
        ));
    }
    assert!(matches!(verified.check_file("other.exe", FILE), Err(UpdateError::UnknownFile(_))));
}

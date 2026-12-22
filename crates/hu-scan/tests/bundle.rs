//! Which threat data is accepted.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use hu_scan::bundle::{self, Bundle, BundleError, pack};
use hu_scan::hashes::{sha256, to_hex};
use hu_update::{FileEntry, Installed, Intent, Kind, Manifest, TrustedKeys, UpdateError};
use minisign::KeyPair;
use time::{Duration, OffsetDateTime};

struct Publisher(KeyPair);

impl Publisher {
    fn new() -> Self {
        Self(KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap())
    }

    fn publish(&self, folder: &Path, version: &str) {
        let now = OffsetDateTime::now_utc();
        let mut files = Vec::new();
        for (name, content) in [(bundle::RULES, "rules"), (bundle::HASHES, "# none\n")] {
            let content = pack(content.as_bytes()).unwrap();
            fs::write(folder.join(name), &content).unwrap();
            files.push(FileEntry {
                name: name.into(),
                size: content.len() as u64,
                sha256: to_hex(&sha256(&content)),
            });
        }
        let manifest = Manifest {
            schema: 1,
            kind: Kind::Rules,
            channel: "stable".into(),
            version: version.parse().unwrap(),
            published_at: now,
            expires_at: now + Duration::days(14),
            files,
        };
        let manifest = serde_json::to_vec(&manifest).unwrap();
        let signature = minisign::sign(None, &self.0.sk, manifest.as_slice(), None, None).unwrap();
        fs::write(folder.join(bundle::MANIFEST), manifest).unwrap();
        fs::write(folder.join(bundle::SIGNATURE), signature.to_string()).unwrap();
    }

    fn open(&self, folder: &Path) -> Result<Bundle, BundleError> {
        let installed = Installed {
            kind: Kind::Rules,
            channel: "stable".into(),
            version: "1.0.0".parse().unwrap(),
        };
        let keys = TrustedKeys::new([self.0.pk.to_base64().as_str()]).unwrap();
        Bundle::open_signed(folder, &keys, &installed, &Intent::Update, OffsetDateTime::now_utc())
    }
}

#[test]
fn a_signed_newer_bundle_is_accepted() {
    let (publisher, folder) = (Publisher::new(), tempfile::tempdir().unwrap());
    publisher.publish(folder.path(), "1.1.0");
    let bundle = publisher.open(folder.path()).unwrap();
    assert_eq!((bundle.version.to_string(), bundle.rules), ("1.1.0".into(), b"rules".to_vec()));
}

#[test]
fn a_foreign_signature_an_old_version_and_a_cut_off_file_are_refused() {
    let (publisher, folder) = (Publisher::new(), tempfile::tempdir().unwrap());
    let folder = folder.path();

    Publisher::new().publish(folder, "1.1.0");
    let refused = publisher.open(folder).unwrap_err();
    assert!(matches!(refused, BundleError::Refused(UpdateError::BadSignature)), "{refused}");

    publisher.publish(folder, "0.9.0");
    let refused = publisher.open(folder).unwrap_err();
    assert!(matches!(refused, BundleError::Refused(UpdateError::NotNewer { .. })), "{refused}");

    publisher.publish(folder, "1.1.0");
    let whole = fs::read(folder.join(bundle::RULES)).unwrap();
    fs::write(folder.join(bundle::RULES), &whole[..whole.len() - 1]).unwrap();
    let refused = publisher.open(folder).unwrap_err();
    assert!(matches!(refused, BundleError::Refused(UpdateError::WrongFile(_))), "{refused}");

    fs::remove_file(folder.join(bundle::SIGNATURE)).unwrap();
    assert!(publisher.open(folder).is_err());
}

#[test]
fn a_file_that_unpacks_to_far_too_much_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    fs::write(folder.join(bundle::VERSION), "1.0.0").unwrap();
    fs::write(folder.join(bundle::HASHES), pack(b"").unwrap()).unwrap();
    fs::write(folder.join(bundle::RULES), pack(&vec![b' '; 65 << 20]).unwrap()).unwrap();
    assert!(matches!(Bundle::open_shipped(folder), Err(BundleError::TooLarge(_))));
}

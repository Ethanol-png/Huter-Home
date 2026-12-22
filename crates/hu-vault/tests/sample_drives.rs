//! Opens drives that were made earlier, on another PC. If one of these fails,
//! the format has changed, and drives people already have would stop opening.
//!
//! The drives are in `tests/data`. They were made by `make_the_samples` below
//! and hold nothing private; the password and keys are only for these tests.
//! Never remake them to get this test to pass: a new format gets a new version
//! number and new samples next to the old ones.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use hu_crypto::{
    Cipher,
    authenticator::{PendingSetup, SetupKey},
    kdf::KdfParams,
    pq::KeyPair,
};
use hu_vault::{
    Method, NewMethod, NewVault, SecondFactor, Secret, Vault, VaultPath, trust::MemoryTrustStore,
};

const NOW: u64 = 1_800_000_000;
const PASSWORD: &str = "sample otter lamp gravel";
const FILES: [(&str, &str); 2] =
    [("Hello.txt", "Hello from version 1.\n"), ("Größe/Straße 7.txt", "Umlauts work too.\n")];
const SAMPLES: [(&str, Method, Cipher); 3] = [
    ("v1-password", Method::Password, Cipher::Aes256Gcm),
    ("v1-authenticator", Method::PasswordAuthenticator, Cipher::XChaCha20Poly1305),
    ("v1-post-quantum", Method::PostQuantum, Cipher::Aes256GcmSiv),
];

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn holds_the_files(vault: &Vault) {
    for (name, content) in FILES {
        let mut text = String::new();
        vault.open(&VaultPath::new(name).unwrap()).unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, content);
    }
    assert_eq!(vault.check().intact, FILES.len() as u64);
    assert!(vault.repairs().is_empty());
}

#[test]
fn drives_made_by_version_1_still_open() {
    let text = |name: &str| fs::read_to_string(data().join(name)).unwrap().trim().to_owned();
    let key_file = fs::read(data().join("v1-post-quantum-key.txt")).unwrap();
    let setup_key = text("v1-authenticator.setup-key");
    let temp = tempfile::tempdir().unwrap();

    for (name, method, cipher) in SAMPLES {
        let folder = temp.path().join(name);
        copy(&data().join(name), &folder);
        let info = Vault::inspect(&folder).unwrap();
        assert_eq!((info.method, info.cipher), (method, cipher));

        let secret = if method.needs_key_file() {
            Secret::KeyFile { file: &key_file, passphrase: PASSWORD }
        } else {
            Secret::Password(PASSWORD)
        };
        let second = SecondFactor::SetupKey { key: &setup_key, remember: false };
        let second = method.needs_authenticator().then_some(&second);
        let trust = MemoryTrustStore::default();
        holds_the_files(&Vault::unlock(&folder, &secret, second, &trust, NOW).unwrap());

        let code = text(&format!("{name}.recovery-code"));
        let code = Secret::RecoveryCode(&code);
        holds_the_files(&Vault::unlock(&folder, &code, None, &trust, NOW).unwrap());
    }
}

/// How the samples were made. Refuses to replace one.
#[test]
#[ignore = "only for adding samples of a new format version"]
fn make_the_samples() {
    let key = KeyPair::generate();
    let public_key = key.public_key();
    let pending = PendingSetup::new("Sample").unwrap();
    let setup = pending.confirm(&pending.setup_key().code_at(NOW), NOW).unwrap();

    for (name, method, cipher) in SAMPLES {
        let folder = data().join(name);
        let new = NewVault {
            name: "Sample drive",
            cipher,
            kdf: KdfParams::MINIMUM,
            method: match method {
                Method::Password => NewMethod::Password { password: PASSWORD },
                Method::PasswordAuthenticator => {
                    NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup }
                }
                Method::PostQuantum => NewMethod::PostQuantum { public_key: &public_key },
                Method::PostQuantumAuthenticator => {
                    NewMethod::PostQuantumAuthenticator { public_key: &public_key, setup: &setup }
                }
            },
        };
        let mut made = Vault::create(&folder, &new, &MemoryTrustStore::default(), NOW).unwrap();
        for (path, content) in FILES {
            let path = VaultPath::new(path).unwrap();
            made.vault.add(&path, content.as_bytes(), Some(NOW), false).unwrap();
        }
        fs::write(
            data().join(format!("{name}.recovery-code")),
            format!("{}\n", made.recovery_code.to_text().as_str()),
        )
        .unwrap();
    }
    let setup_key: &SetupKey = pending.setup_key();
    fs::write(
        data().join("v1-authenticator.setup-key"),
        format!("{}\n", setup_key.to_text().as_str()),
    )
    .unwrap();
    fs::write(data().join("v1-post-quantum-key.txt"), key.to_key_file(PASSWORD).unwrap()).unwrap();
}

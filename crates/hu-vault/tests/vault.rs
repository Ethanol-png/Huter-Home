//! Whole-drive tests. Everything happens in temporary folders; no test ever
//! touches a real drive.

#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use hu_crypto::{
    Cipher,
    authenticator::{CodeError, ConfirmedSetup, PendingSetup},
    kdf::KdfParams,
    pq::KeyPair,
    recovery::RecoveryCode,
};
use hu_vault::{
    Method, NewMethod, NewVault, SecondFactor, Secret, Vault, VaultError, VaultPath,
    trust::{MemoryTrustStore, TrustStore},
};
use tempfile::TempDir;

const NOW: u64 = 1_800_000_000;
const PASSWORD: &str = "otter-lamp-gravel-sunday";

struct Stick {
    dir: TempDir,
    trust: MemoryTrustStore,
}

impl Stick {
    fn new() -> Self {
        Self { dir: tempfile::tempdir().unwrap(), trust: MemoryTrustStore::default() }
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("Huter Drive")
    }

    fn create(&self, cipher: Cipher, method: NewMethod<'_>) -> (Vault, RecoveryCode) {
        let new = NewVault { name: "Holiday stick", cipher, method, kdf: KdfParams::MINIMUM };
        let made = Vault::create(&self.folder(), &new, &self.trust, NOW).unwrap();
        (made.vault, made.recovery_code)
    }

    fn with_password(&self) -> (Vault, RecoveryCode) {
        self.create(Cipher::default(), NewMethod::Password { password: PASSWORD })
    }

    fn unlock(&self) -> Result<Vault, VaultError> {
        self.unlock_with(&Secret::Password(PASSWORD), None)
    }

    fn unlock_with(
        &self,
        secret: &Secret<'_>,
        second: Option<&SecondFactor<'_>>,
    ) -> Result<Vault, VaultError> {
        Vault::unlock(&self.folder(), secret, second, &self.trust, NOW)
    }
}

fn path(text: &str) -> VaultPath {
    VaultPath::new(text).unwrap()
}

fn read(vault: &Vault, name: &str) -> Result<Vec<u8>, VaultError> {
    let mut out = Vec::new();
    vault.open(&path(name))?.read_to_end(&mut out)?;
    Ok(out)
}

fn add(vault: &mut Vault, name: &str, content: &[u8]) {
    vault.add(&path(name), content, Some(NOW), false).unwrap();
}

fn names(vault: &Vault) -> Vec<String> {
    vault.list().into_iter().map(|e| e.path.to_string()).collect()
}

fn confirmed() -> ConfirmedSetup {
    let setup = PendingSetup::new("Holiday stick").unwrap();
    let code = setup.setup_key().code_at(NOW - 60);
    setup.confirm(&code, NOW - 60).unwrap()
}

/// Every file under a folder with its content.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap().path();
            if entry.is_dir() {
                todo.push(entry);
            } else {
                let content = fs::read(&entry).unwrap();
                all.insert(entry, content);
            }
        }
    }
    all
}

fn objects(stick: &Stick) -> Vec<PathBuf> {
    snapshot(&stick.folder().join("files")).into_keys().collect()
}

fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn every_type_with_every_cipher_opens_again() {
    let pair = KeyPair::generate();
    let public = pair.public_key();
    // `age-keygen -pq` style file, so the test doesn't wait for scrypt.
    let key_file = include_bytes!("../../hu-crypto/tests/data/age-cli-key.txt");
    let file_pair = KeyPair::from_key_file(key_file, "").unwrap();
    assert_ne!(public, file_pair.public_key());
    let public = file_pair.public_key();
    let setup = confirmed();

    for cipher in Cipher::ALL {
        for method in Method::ALL {
            let stick = Stick::new();
            let new = match method {
                Method::Password => NewMethod::Password { password: PASSWORD },
                Method::PasswordAuthenticator => {
                    NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup }
                }
                Method::PostQuantum => NewMethod::PostQuantum { public_key: &public },
                Method::PostQuantumAuthenticator => {
                    NewMethod::PostQuantumAuthenticator { public_key: &public, setup: &setup }
                }
            };
            let (mut vault, recovery) = stick.create(cipher, new);
            add(&mut vault, "a/b.txt", b"hello");
            assert_eq!(vault.is_trusted_pc(), method.needs_authenticator());
            drop(vault);

            let info = Vault::inspect(&stick.folder()).unwrap();
            assert_eq!((info.method, info.cipher), (method, cipher));
            assert_eq!(info.name, "Holiday stick");

            let secret = if method.needs_key_file() {
                Secret::KeyFile { file: key_file, passphrase: "" }
            } else {
                Secret::Password(PASSWORD)
            };
            let code = setup.setup_key().code_at(NOW);
            let second = method.needs_authenticator().then_some(SecondFactor::Code(&code));
            let vault = stick.unlock_with(&secret, second.as_ref()).unwrap();
            assert_eq!(read(&vault, "a/b.txt").unwrap(), b"hello");
            assert!(vault.repairs().is_empty());
            drop(vault);

            let text = recovery.to_text();
            let vault = stick.unlock_with(&Secret::RecoveryCode(&text), None).unwrap();
            assert_eq!(read(&vault, "a/b.txt").unwrap(), b"hello");
        }
    }
}

#[test]
fn wrong_secrets_fail_cleanly_and_change_nothing() {
    let stick = Stick::new();
    drop(stick.with_password());
    let before = snapshot(&stick.folder());
    let other = RecoveryCode::generate().unwrap().to_text();
    for secret in [
        Secret::Password("Otter-lamp-gravel-sunday"),
        Secret::Password(""),
        Secret::RecoveryCode(&other),
    ] {
        assert!(matches!(stick.unlock_with(&secret, None), Err(VaultError::WrongSecret)));
    }
    let key_file = Secret::KeyFile { file: b"x", passphrase: "x" };
    assert!(matches!(stick.unlock_with(&key_file, None), Err(VaultError::WrongKind(_))));
    assert_eq!(snapshot(&stick.folder()), before);
}

#[test]
fn a_copied_authenticator_drive_does_not_open_with_the_password() {
    let stick = Stick::new();
    let setup = confirmed();
    let method = NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup };
    drop(stick.create(Cipher::default(), method));
    let thief = MemoryTrustStore::default();
    let secret = Secret::Password(PASSWORD);
    let open = |second: Option<&SecondFactor<'_>>, now| {
        Vault::unlock(&stick.folder(), &secret, second, &thief, now)
    };

    assert!(matches!(open(None, NOW), Err(VaultError::NeedsSecondFactor)));
    // Not even the right code is enough on a PC that lacks the setup key.
    let code = setup.setup_key().code_at(NOW);
    assert!(matches!(open(Some(&SecondFactor::Code(&code)), NOW), Err(VaultError::NewPc)));
    let guess = hu_crypto::authenticator::SetupKey::generate().unwrap().to_text();
    let guess = SecondFactor::SetupKey { key: &guess, remember: true };
    assert!(matches!(open(Some(&guess), NOW), Err(VaultError::WrongSecret)));

    // Pretending in the header that it is a plain password drive.
    let header = stick.folder().join("header.huter");
    let real = fs::read_to_string(&header).unwrap();
    let forged = real
        .replace("password-authenticator", "password")
        .replace("\"authenticator\":true", "\"authenticator\":false");
    assert_ne!(real, forged);
    fs::write(&header, &forged).unwrap();
    fs::write(stick.folder().join("header.backup"), &forged).unwrap();
    assert!(matches!(open(None, NOW), Err(VaultError::WrongSecret)));
    fs::write(&header, &real).unwrap();

    // The owner, on a new PC, with the card.
    let key = setup.setup_key().to_text();
    let vault = open(Some(&SecondFactor::SetupKey { key: &key, remember: false }), NOW).unwrap();
    assert!(!vault.is_trusted_pc());
    drop(vault);
    assert!(matches!(open(Some(&SecondFactor::Code(&code)), NOW), Err(VaultError::NewPc)));
    let vault = open(Some(&SecondFactor::SetupKey { key: &key, remember: true }), NOW).unwrap();
    assert!(vault.is_trusted_pc());
    drop(vault);
    open(Some(&SecondFactor::Code(&code)), NOW).unwrap();
}

#[test]
fn codes_work_once_and_wrong_ones_are_counted() {
    let stick = Stick::new();
    let setup = confirmed();
    let method = NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup };
    drop(stick.create(Cipher::default(), method));
    let secret = Secret::Password(PASSWORD);
    let open = |code: &str, now| {
        let second = SecondFactor::Code(code);
        Vault::unlock(&stick.folder(), &secret, Some(&second), &stick.trust, now)
    };
    let code = setup.setup_key().code_at(NOW);
    // The right code with the wrong password doesn't use the code up.
    let wrong = Vault::unlock(
        &stick.folder(),
        &Secret::Password("nope"),
        Some(&SecondFactor::Code(&code)),
        &stick.trust,
        NOW,
    );
    assert!(matches!(wrong, Err(VaultError::WrongSecret)));
    drop(open(&code, NOW).unwrap());
    assert!(matches!(open(&code, NOW + 1), Err(VaultError::Code(CodeError::AlreadyUsed))));

    let later = NOW + 600;
    let good = setup.setup_key().code_at(later);
    let bad = if good == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        let _ = open(bad, later);
    }
    assert!(matches!(open(&good, later), Err(VaultError::TooManyTries { wait_seconds: 30 })));
    let after = later + 30;
    drop(open(&setup.setup_key().code_at(after), after).unwrap());
}

#[test]
fn nothing_secret_is_readable_on_the_stick() {
    let stick = Stick::new();
    let setup = confirmed();
    let method = NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup };
    let (mut vault, recovery) = stick.create(Cipher::default(), method);
    add(&mut vault, "Passport scans/passport.txt", b"document number K1234567");
    drop(vault);

    let card = recovery.to_text();
    let setup_text = setup.setup_key().to_text().replace(' ', "");
    let factor = setup.setup_key().factor();
    let secrets: [&[u8]; 8] = [
        PASSWORD.as_bytes(),
        card.as_bytes(),
        setup_text.as_bytes(),
        setup.setup_key().expose(),
        factor.expose().as_slice(),
        b"Passport",
        b"passport",
        b"K1234567",
    ];
    for (file, content) in snapshot(stick.dir.path()) {
        for secret in secrets {
            assert!(!holds(&content, secret), "{}", file.display());
        }
        let name = file.to_string_lossy().to_lowercase();
        assert!(!name.contains("passport"));
    }
}

#[test]
fn weak_passwords_and_odd_names_are_refused_before_anything_is_written() {
    let stick = Stick::new();
    for (name, password) in
        [("Stick", "password1"), ("Stick", ""), ("", PASSWORD), ("a\nb", PASSWORD)]
    {
        let method = NewMethod::Password { password };
        let new = NewVault { name, cipher: Cipher::default(), method, kdf: KdfParams::MINIMUM };
        assert!(Vault::create(&stick.folder(), &new, &stick.trust, NOW).is_err());
        assert!(!stick.folder().exists());
    }
}

#[test]
fn existing_files_are_never_overwritten_by_a_new_vault() {
    let stick = Stick::new();
    fs::create_dir(stick.folder()).unwrap();
    fs::write(stick.folder().join("photo.jpg"), b"mine").unwrap();
    let method = NewMethod::Password { password: PASSWORD };
    let new = NewVault { name: "x", cipher: Cipher::default(), method, kdf: KdfParams::MINIMUM };
    let result = Vault::create(&stick.folder(), &new, &stick.trust, NOW);
    assert!(matches!(result, Err(VaultError::NotEmpty)));
    assert_eq!(fs::read(stick.folder().join("photo.jpg")).unwrap(), b"mine");
}

#[test]
fn a_damaged_header_is_repaired_from_its_backup() {
    for damage in [None, Some(&b""[..]), Some(b"garbage"), Some(b"HUTER-DRIVE 1\n{}\nmac AA\n")] {
        for name in ["header.huter", "header.backup"] {
            let stick = Stick::new();
            let (mut vault, _) = stick.with_password();
            add(&mut vault, "a.txt", b"a");
            drop(vault);
            let file = stick.folder().join(name);
            let good = fs::read(&file).unwrap();
            match damage {
                None => fs::remove_file(&file).unwrap(),
                Some(bytes) => fs::write(&file, bytes).unwrap(),
            }
            let vault = stick.unlock().unwrap();
            assert_eq!(vault.repairs(), ["header"]);
            assert_eq!(read(&vault, "a.txt").unwrap(), b"a");
            assert_eq!(fs::read(&file).unwrap(), good);
        }
    }
}

#[test]
fn hopeless_headers_give_a_clear_answer() {
    let stick = Stick::new();
    assert!(matches!(stick.unlock(), Err(VaultError::NotAVault)));
    drop(stick.with_password());
    let set = |bytes: &[u8]| {
        for name in ["header.huter", "header.backup"] {
            fs::write(stick.folder().join(name), bytes).unwrap();
        }
    };
    let good = fs::read(stick.folder().join("header.huter")).unwrap();
    set(&good[..good.len() / 2]);
    assert!(matches!(stick.unlock(), Err(VaultError::DamagedHeader)));
    set(&vec![b'a'; 1 << 20]);
    assert!(stick.unlock().is_err());
    // Right password, but someone renamed the drive behind the owner's back.
    set(String::from_utf8(good).unwrap().replace("Holiday stick", "Holiday stock").as_bytes());
    assert!(matches!(stick.unlock(), Err(VaultError::DamagedHeader)));
}

#[test]
fn losing_the_file_list_loses_no_files() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "Photos/cat.jpg", b"meow");
    add(&mut vault, "notes.txt", b"");
    drop(vault);
    for name in ["index.huter", "index.backup", "index.new"] {
        let _ = fs::remove_file(stick.folder().join(name));
    }
    let vault = stick.unlock().unwrap();
    assert_eq!(vault.repairs(), ["index", "files"]);
    assert_eq!(names(&vault), ["Photos", "Photos/cat.jpg", "notes.txt"]);
    assert_eq!(read(&vault, "Photos/cat.jpg").unwrap(), b"meow");
    drop(vault);
    assert!(stick.unlock().unwrap().repairs().is_empty());
}

/// Rebuilds what the stick looks like if it is pulled out between any two
/// steps of adding, replacing and removing files.
#[test]
fn pulling_the_stick_out_at_any_moment_is_survivable() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "old.txt", b"old");
    drop(vault);
    let before = snapshot(&stick.folder());

    let mut vault = stick.unlock().unwrap();
    add(&mut vault, "new.txt", b"new");
    drop(vault);
    let after = snapshot(&stick.folder());

    let restore = |state: &BTreeMap<PathBuf, Vec<u8>>| {
        fs::remove_dir_all(stick.folder()).unwrap();
        for (file, content) in state {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
    };
    let index = |name: &str| stick.folder().join(name);
    let object = after
        .keys()
        .find(|f| !before.contains_key(*f) && f.to_string_lossy().contains("files"))
        .unwrap();

    // 1. Half-written file.
    let mut state = before.clone();
    state.insert(object.with_extension("part"), after[object][..20].to_vec());
    restore(&state);
    let vault = stick.unlock().unwrap();
    assert_eq!(names(&vault), ["old.txt"]);
    assert!(!object.with_extension("part").exists());
    drop(vault);

    // 2. File complete, list not saved yet.
    let mut state = before.clone();
    state.insert(object.clone(), after[object].clone());
    restore(&state);
    let vault = stick.unlock().unwrap();
    assert_eq!(names(&vault), ["new.txt", "old.txt"]);
    assert_eq!(read(&vault, "new.txt").unwrap(), b"new");
    drop(vault);

    // 3. New list half written next to the old one.
    let mut state = before.clone();
    state.insert(object.clone(), after[object].clone());
    state.insert(index("index.new"), after[&index("index.huter")][..40].to_vec());
    restore(&state);
    assert_eq!(names(&stick.unlock().unwrap()), ["new.txt", "old.txt"]);

    // 4. New list complete, old one already moved aside, new one not yet in place.
    let mut state = after.clone();
    let newest = state.remove(&index("index.huter")).unwrap();
    state.insert(index("index.new"), newest);
    restore(&state);
    assert_eq!(names(&stick.unlock().unwrap()), ["new.txt", "old.txt"]);
}

#[test]
fn removed_files_stay_removed_even_if_the_stick_was_pulled() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "secret.txt", b"secret");
    let object = objects(&stick).remove(0);
    let content = fs::read(&object).unwrap();
    vault.remove(&path("secret.txt")).unwrap();
    assert!(!object.exists());
    drop(vault);
    // As if the deletion never reached the stick.
    fs::create_dir_all(object.parent().unwrap()).unwrap();
    fs::write(&object, content).unwrap();
    let vault = stick.unlock().unwrap();
    assert!(names(&vault).is_empty());
    assert!(!object.exists());
}

#[test]
fn damaged_and_swapped_files_are_named_and_never_copied_out() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "a.bin", &[1; 100_000]);
    let first = objects(&stick);
    add(&mut vault, "b.bin", &[2; 100_000]);
    let second = objects(&stick).into_iter().find(|o| !first.contains(o)).unwrap();
    let (a, b) = (&first[0], &second);
    assert_eq!(vault.check().intact, 2);
    let out = tempfile::tempdir().unwrap();

    // Swapped with each other: both are real files, in the wrong place.
    let (bytes_a, bytes_b) = (fs::read(a).unwrap(), fs::read(b).unwrap());
    fs::write(a, &bytes_b).unwrap();
    fs::write(b, &bytes_a).unwrap();
    assert_eq!(vault.check().damaged, [path("a.bin"), path("b.bin")]);

    // One changed byte near the end.
    let mut bad = bytes_a.clone();
    let at = bad.len() - 100;
    bad[at] ^= 1;
    fs::write(a, &bad).unwrap();
    fs::write(b, &bytes_b).unwrap();
    assert_eq!(vault.check().damaged, [path("a.bin")]);
    let err = vault.copy_out(&path("a.bin"), out.path()).unwrap_err();
    assert_eq!(err.code(), "damaged-file");
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);

    // Cut short, then gone.
    fs::write(a, &bytes_a[..bytes_a.len() / 2]).unwrap();
    assert_eq!(vault.check().damaged, [path("a.bin")]);
    fs::remove_file(a).unwrap();
    assert_eq!(vault.check().missing, [path("a.bin")]);
    assert_eq!(read(&vault, "b.bin").unwrap(), [2; 100_000]);
}

#[test]
fn folders_come_in_and_go_out_whole() {
    let pc = tempfile::tempdir().unwrap();
    let source = pc.path().join("Documents");
    fs::create_dir_all(source.join("tax/2026")).unwrap();
    fs::create_dir_all(source.join("empty")).unwrap();
    fs::write(source.join("tax/2026/return.pdf"), vec![7; 200_000]).unwrap();
    fs::write(source.join("hüter.txt"), "ü").unwrap();
    // USB stick formats have no links, so this may not be possible.
    #[cfg(unix)]
    let links = std::os::unix::fs::symlink("/etc/passwd", source.join("link")).is_ok();
    #[cfg(not(unix))]
    let links = false;

    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    let mut seen = 0;
    let mut progress = |bytes| {
        seen = bytes;
        true
    };
    let report = vault.add_from_pc(&source, Some(&path("PC")), false, &mut progress).unwrap();
    assert_eq!((report.added, report.bytes), (2, 200_002));
    assert_eq!(seen, 200_002);
    assert_eq!(report.skipped.len(), usize::from(links));
    assert!(source.join("tax/2026/return.pdf").exists());
    assert_eq!(
        names(&vault),
        [
            "PC",
            "PC/Documents",
            "PC/Documents/empty",
            "PC/Documents/hüter.txt",
            "PC/Documents/tax",
            "PC/Documents/tax/2026",
            "PC/Documents/tax/2026/return.pdf"
        ]
    );

    let out = tempfile::tempdir().unwrap();
    vault.copy_out(&path("PC/Documents"), out.path()).unwrap();
    let whole = out.path().join("Documents");
    assert_eq!(fs::read(whole.join("tax/2026/return.pdf")).unwrap(), vec![7; 200_000]);
    assert!(whole.join("empty").is_dir());
    vault.copy_out(&path("PC/Documents/hüter.txt"), out.path()).unwrap();
    let again = vault.copy_out(&path("PC/Documents/hüter.txt"), out.path()).unwrap();
    assert_eq!(again, [out.path().join("hüter (2).txt")]);
}

#[test]
fn originals_are_only_deleted_after_a_matching_read_back() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    // The stick's own files sit next to the vault folder.
    let root = stick.dir.path();
    fs::write(root.join("a.txt"), b"a").unwrap();
    fs::write(root.join("b.txt"), b"b").unwrap();
    fs::create_dir(root.join("System Volume Information")).unwrap();
    let report = vault.add_from_pc(root, None, true, &mut |_| true).unwrap();
    assert_eq!((report.added, report.originals_deleted), (2, 2));
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert!(!root.join("a.txt").exists());
    let name = root.file_name().unwrap().to_str().unwrap();
    let b = format!("{name}/b.txt");
    assert_eq!(names(&vault), [name, &format!("{name}/a.txt"), &b]);
    drop(vault);
    assert_eq!(read(&stick.unlock().unwrap(), &b).unwrap(), b"b");
}

#[test]
fn moving_in_takes_what_lies_beside_the_drive_and_nothing_else() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "letter.txt", b"the one inside");
    add(&mut vault, "same.txt", b"moved before");
    let root = stick.dir.path();
    fs::create_dir_all(root.join("Photos/empty")).unwrap();
    fs::write(root.join("Photos/cat.jpg"), b"meow").unwrap();
    fs::write(root.join("letter.txt"), b"a newer one").unwrap();
    // As a move that stopped before it could delete the original leaves it.
    fs::write(root.join("same.txt"), b"moved before").unwrap();
    for kept in ["System Volume Information", "Huter Backup"] {
        fs::create_dir(root.join(kept)).unwrap();
        fs::write(root.join(kept).join("theirs"), b"x").unwrap();
    }
    fs::write(root.join("Open Huter Drive.exe"), b"app").unwrap();

    let report = vault.move_in(&mut |_| true).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!((report.added, report.originals_deleted), (2, 3));
    let mut left: Vec<String> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(
        left,
        ["Huter Backup", "Huter Drive", "Open Huter Drive.exe", "System Volume Information"]
    );
    assert_eq!(
        names(&vault),
        ["Photos", "Photos/cat.jpg", "Photos/empty", "letter (2).txt", "letter.txt", "same.txt"]
    );
    assert_eq!(read(&vault, "letter.txt").unwrap(), b"the one inside");
    assert_eq!(read(&vault, "letter (2).txt").unwrap(), b"a newer one");
    drop(vault);
    assert_eq!(read(&stick.unlock().unwrap(), "Photos/cat.jpg").unwrap(), b"meow");
}

#[test]
fn a_drive_pulled_while_files_go_in_says_so_and_keeps_the_originals() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    let pc = tempfile::tempdir().unwrap();
    for n in 0..3 {
        fs::write(pc.path().join(format!("{n}.bin")), vec![n; 300_000]).unwrap();
    }
    let gone = stick.dir.path().join("gone");
    let mut pulled = false;
    let result = vault.add_from_pc(pc.path(), None, true, &mut |_| {
        // Windows doesn't let go of a folder with an open file in it.
        pulled = pulled || fs::rename(stick.folder(), &gone).is_ok();
        true
    });
    if pulled {
        assert!(matches!(result, Err(VaultError::Unplugged)), "{result:?}");
        assert_eq!(fs::read_dir(pc.path()).unwrap().count(), 3);
    }
}

#[test]
fn a_name_that_is_taken_keeps_both_the_file_and_the_original() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "a.txt", b"first");
    fs::write(stick.dir.path().join("a.txt"), b"second").unwrap();
    let report =
        vault.add_from_pc(&stick.dir.path().join("a.txt"), None, true, &mut |_| true).unwrap();
    assert_eq!((report.added, report.originals_deleted), (0, 0));
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(read(&vault, "a.txt").unwrap(), b"first");
    assert!(stick.dir.path().join("a.txt").exists());
}

#[test]
fn files_and_folders_can_be_moved_replaced_and_removed() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    add(&mut vault, "a/x.txt", b"x");
    add(&mut vault, "ab.txt", b"ab");
    vault.rename(&path("a"), &path("c/d")).unwrap();
    assert_eq!(names(&vault), ["ab.txt", "c", "c/d", "c/d/x.txt"]);
    assert_eq!(read(&vault, "c/d/x.txt").unwrap(), b"x");
    assert!(vault.rename(&path("c"), &path("c/e")).is_err());
    assert!(matches!(
        vault.rename(&path("ab.txt"), &path("c/d/x.txt")),
        Err(VaultError::Exists(_))
    ));
    assert!(vault.add(&path("ab.txt/inside"), &b""[..], None, false).is_err());
    assert!(vault.add(&path("c"), &b""[..], None, false).is_err());
    vault.add(&path("ab.txt"), &b"new"[..], None, true).unwrap();
    assert_eq!(read(&vault, "ab.txt").unwrap(), b"new");
    assert_eq!(objects(&stick).len(), 2);
    vault.remove(&path("c")).unwrap();
    vault.create_folder(&path("empty/inner")).unwrap();
    assert_eq!(names(&vault), ["ab.txt", "empty", "empty/inner"]);
    assert!(matches!(vault.remove(&path("c")), Err(VaultError::NotFound(_))));
    drop(vault);
    let vault = stick.unlock().unwrap();
    assert_eq!(names(&vault), ["ab.txt", "empty", "empty/inner"]);
    assert_eq!(objects(&stick).len(), 1);
}

#[test]
fn only_one_program_can_have_it_open() {
    let stick = Stick::new();
    let (vault, _) = stick.with_password();
    assert!(matches!(stick.unlock(), Err(VaultError::InUse)));
    drop(vault);
    stick.unlock().unwrap();
}

#[test]
fn passwords_types_and_recovery_codes_can_be_changed() {
    let stick = Stick::new();
    let (mut vault, first_code) = stick.with_password();
    add(&mut vault, "a.txt", b"a");
    let new = "copper-window-thirteen-elk";
    assert!(matches!(
        vault.change_password("password", KdfParams::MINIMUM),
        Err(VaultError::WeakPassword)
    ));
    vault.change_password(new, KdfParams::MINIMUM).unwrap();
    let second_code = vault.new_recovery_code().unwrap();
    drop(vault);
    assert!(matches!(stick.unlock(), Err(VaultError::WrongSecret)));
    let old = first_code.to_text();
    assert!(stick.unlock_with(&Secret::RecoveryCode(&old), None).is_err());
    stick.unlock_with(&Secret::Password(new), None).unwrap();

    // Lost the password: the card opens it, and an authenticator is added.
    let card = second_code.to_text();
    let mut vault = stick.unlock_with(&Secret::RecoveryCode(&card), None).unwrap();
    let setup = confirmed();
    let method = NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup };
    vault.change_lock(&method, KdfParams::MINIMUM, &stick.trust).unwrap();
    assert!(vault.is_trusted_pc());
    vault.change_password(new, KdfParams::MINIMUM).unwrap();
    drop(vault);
    assert!(matches!(
        stick.unlock_with(&Secret::Password(new), None),
        Err(VaultError::NeedsSecondFactor)
    ));
    let code = setup.setup_key().code_at(NOW);
    let mut vault =
        stick.unlock_with(&Secret::Password(new), Some(&SecondFactor::Code(&code))).unwrap();
    assert_eq!(read(&vault, "a.txt").unwrap(), b"a");

    // And back to a plain password, which makes this PC forget the drive.
    vault
        .change_lock(&NewMethod::Password { password: PASSWORD }, KdfParams::MINIMUM, &stick.trust)
        .unwrap();
    assert!(stick.trust.load(vault.info().drive_id).unwrap().is_none());
    drop(vault);
    stick.unlock().unwrap();
}

/// A drive made for somebody else's public key: whoever makes it doesn't need
/// their key file.
#[test]
fn a_drive_can_be_made_for_someone_else() {
    let theirs =
        KeyPair::from_key_file(include_bytes!("../../hu-crypto/tests/data/age-cli-key.txt"), "")
            .unwrap();
    let stick = Stick::new();
    let public_key = theirs.public_key();
    drop(stick.create(Cipher::default(), NewMethod::PostQuantum { public_key: &public_key }));
    let mine = KeyPair::generate();
    let wrong = mine.to_key_file("some passphrase").unwrap();
    let secret = Secret::KeyFile { file: &wrong, passphrase: "some passphrase" };
    assert!(matches!(stick.unlock_with(&secret, None), Err(VaultError::WrongSecret)));
    let secret = Secret::Password(PASSWORD);
    assert!(matches!(stick.unlock_with(&secret, None), Err(VaultError::WrongKind(_))));
}

#[test]
fn an_empty_drive_survives_a_copy_without_empty_folders() {
    let stick = Stick::new();
    drop(stick.with_password());
    fs::remove_dir(stick.folder().join("files")).unwrap();
    let mut vault = stick.unlock().unwrap();
    add(&mut vault, "a.txt", b"a");
    assert_eq!(read(&vault, "a.txt").unwrap(), b"a");
}

#[test]
fn a_drive_that_is_gone_is_not_made_again() {
    let stick = Stick::new();
    let (mut vault, _) = stick.with_password();
    // Windows doesn't let go of a folder with open files.
    if fs::rename(stick.folder(), stick.dir.path().join("unplugged")).is_ok() {
        let result = vault.add(&path("a.txt"), &b"a"[..], None, false);
        assert!(matches!(result, Err(VaultError::Io(_))));
        assert!(!stick.folder().exists());
    }
}

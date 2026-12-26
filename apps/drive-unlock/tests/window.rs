//! Uses the window the way a person does, with drives in temporary folders.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    fs,
    path::{Path, PathBuf},
    thread::sleep,
    time::Duration,
};

use drive_unlock::{Dialogs, UnlockApp, places};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable as _};
use hu_vault::{
    NewMethod, NewVault, VAULT_FOLDER, Vault, VaultPath,
    crypto::{Cipher, authenticator::PendingSetup, kdf::KdfParams, pq::KeyPair},
    folder,
    trust::MemoryTrustStore,
};
use tempfile::TempDir;

const PASSWORD: &str = "otter-lamp-gravel-sunday";
const NOW: u64 = 1_800_000_000;

type Window = Harness<'static, UnlockApp>;

/// Answers every dialog with the same place.
struct Answers(PathBuf);

impl Dialogs for Answers {
    fn folder(&self, _title: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn files(&self, _title: &str) -> Option<Vec<PathBuf>> {
        Some(vec![self.0.clone()])
    }
}

/// A stick with a drive on it, and its recovery code.
fn stick(method: NewMethod<'_>) -> (TempDir, String) {
    let stick = tempfile::tempdir().unwrap();
    let new =
        NewVault { name: "Papers", cipher: Cipher::default(), method, kdf: KdfParams::MINIMUM };
    let folder = stick.path().join(VAULT_FOLDER);
    let mut made = Vault::create(&folder, &new, &MemoryTrustStore::default(), NOW).unwrap();
    for (name, content) in [("Letter.txt", "hello"), ("Photos/cat.jpg", "meow")] {
        let path = VaultPath::new(name).unwrap();
        made.vault.add(&path, content.as_bytes(), Some(NOW), false).unwrap();
    }
    (stick, made.recovery_code.to_text().to_string())
}

fn window(stick: &Path, answer: &Path) -> Window {
    let place = places::at(stick).unwrap();
    let answers = Box::new(Answers(answer.to_path_buf()));
    let mut window = Harness::builder()
        .with_size([620.0, 640.0])
        .build_eframe(|setup| UnlockApp::with_dialogs(&setup.egui_ctx, vec![place], answers));
    settle(&mut window);
    window
}

/// Lets slow work finish and the window catch up.
fn settle(window: &mut Window) {
    window.run_steps(3);
    while window.state().is_busy() {
        sleep(Duration::from_millis(20));
        window.run_steps(1);
    }
    window.run_steps(3);
}

fn click(window: &mut Window, label: &str) {
    window.get_by_label(label).click();
    settle(window);
}

/// Types into the box with this label. The label itself comes first.
fn fill(window: &mut Window, label: &str, text: &str) {
    window.get_all_by_label(label).last().unwrap().focus();
    window.run_steps(2);
    window.get_all_by_label(label).last().unwrap().type_text(text);
    window.run_steps(2);
}

#[test]
fn a_wrong_password_says_so_and_shows_nothing() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let mut window = window(stick.path(), stick.path());
    fill(&mut window, "Password", "not this one");
    click(&mut window, "Open the drive");
    window.get_by_label("That password or key doesn't open this drive.");
    assert!(window.query_by_label("Letter.txt").is_none());
}

#[test]
fn a_file_can_be_found_and_copied_out() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let desktop = tempfile::tempdir().unwrap();
    let mut window = window(stick.path(), desktop.path());

    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Open the drive");
    window.get_by_label("Letter.txt");
    click(&mut window, "Copy out Letter.txt");
    assert_eq!(fs::read_to_string(desktop.path().join("Letter.txt")).unwrap(), "hello");

    click(&mut window, "Photos");
    window.get_by_label("cat.jpg");
    assert!(window.query_by_label("Letter.txt").is_none());
    click(&mut window, "Up");
    window.get_by_label("Letter.txt");

    click(&mut window, "Lock the drive");
    window.get_by_label("The drive is locked. You can unplug it now.");
    assert!(window.query_by_label("Letter.txt").is_none());
}

#[test]
fn files_added_here_are_encrypted_and_the_originals_stay() {
    let (stick, recovery) = stick(NewMethod::Password { password: PASSWORD });
    let pc = tempfile::tempdir().unwrap();
    let source = pc.path().join("New plan.txt");
    fs::write(&source, "plan").unwrap();
    let mut window = window(stick.path(), &source);

    click(&mut window, "Use the recovery code");
    fill(&mut window, "Recovery code", &recovery);
    click(&mut window, "Open the drive");
    click(&mut window, "Add files");
    window.get_by_label("1 file encrypted onto the drive.");
    window.get_by_label("New plan.txt");
    assert!(source.exists());
}

#[test]
fn a_new_pc_needs_the_setup_key() {
    let pending = PendingSetup::new("Papers").unwrap();
    let setup = pending.confirm(&pending.setup_key().code_at(NOW), NOW).unwrap();
    let (stick, _) = stick(NewMethod::PasswordAuthenticator { password: PASSWORD, setup: &setup });
    let mut window = window(stick.path(), stick.path());

    assert!(window.query_by_label("6-digit code from your authenticator app").is_none());
    fill(&mut window, "Password", PASSWORD);
    fill(&mut window, "Setup key", pending.setup_key().to_text().as_str());
    click(&mut window, "Open the drive");
    window.get_by_label("Letter.txt");
}

#[test]
fn a_key_file_opens_a_post_quantum_drive() {
    let key = KeyPair::generate();
    let (stick, _) = stick(NewMethod::PostQuantum { public_key: &key.public_key() });
    let pc = tempfile::tempdir().unwrap();
    let file = pc.path().join("my key.txt");
    fs::write(&file, key.to_key_file(PASSWORD).unwrap()).unwrap();
    let mut window = window(stick.path(), &file);

    click(&mut window, "Pick the key file");
    window.get_by_label("my key.txt");
    fill(&mut window, "Passphrase for the key file", PASSWORD);
    click(&mut window, "Open the drive");
    window.get_by_label("Letter.txt");
}

#[test]
fn an_unplugged_stick_locks_the_drive() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let mut window = window(stick.path(), stick.path());
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Open the drive");
    window.get_by_label("Letter.txt");

    // Windows doesn't let go of a folder with an open file in it.
    if fs::rename(stick.path().join(VAULT_FOLDER), stick.path().join("gone")).is_ok() {
        settle(&mut window);
        window.get_by_label("The drive was unplugged, so it's locked.");
    }
}

/// The window for a drive that sits on a stick.
fn window_on_a_stick(stick: &Path, answer: &Path) -> Window {
    let mut place = places::at(stick).unwrap();
    place.stick = Some(stick.to_path_buf());
    let answers = Box::new(Answers(answer.to_path_buf()));
    let mut window = Harness::builder()
        .with_size([620.0, 640.0])
        .build_eframe(|setup| UnlockApp::with_dialogs(&setup.egui_ctx, vec![place], answers));
    settle(&mut window);
    window
}

#[test]
fn files_beside_the_drive_move_in_after_a_second_click() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    fs::write(stick.path().join("notes.txt"), "not yet secret").unwrap();
    let mut window = window_on_a_stick(stick.path(), stick.path());
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Open the drive");

    click(&mut window, "Move into the drive…");
    click(&mut window, "Not now");
    assert!(stick.path().join("notes.txt").exists());

    click(&mut window, "Move into the drive…");
    click(&mut window, "Move into the drive");
    window.get_by_label("1 file moved into the encrypted drive.");
    window.get_by_label("notes.txt");
    assert!(!stick.path().join("notes.txt").exists());
    assert!(window.query_by_label("Move into the drive…").is_none());
}

#[test]
fn a_copy_is_never_saved_onto_the_stick() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let mut window = window_on_a_stick(stick.path(), stick.path());
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Open the drive");

    click(&mut window, "Copy out Letter.txt");
    window
        .get_by_label("Pick a folder on this PC. A copy saved on the drive wouldn't be encrypted.");
    assert!(!stick.path().join("Letter.txt").exists());
}

#[test]
fn a_stick_pulled_out_before_the_password_is_typed_is_noticed() {
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let mut window = window(stick.path(), stick.path());
    fill(&mut window, "Password", "half of it");

    fs::remove_dir_all(stick.path().join(VAULT_FOLDER)).unwrap();
    settle(&mut window);
    window.get_by_label("The drive was unplugged, so it's locked.");
}

/// Saves pictures of the window to the folder named in `HU_PICTURES`.
#[cfg(feature = "pictures")]
#[test]
fn pictures() {
    let Some(folder) = std::env::var_os("HU_PICTURES").map(PathBuf::from) else { return };
    let (stick, _) = stick(NewMethod::Password { password: PASSWORD });
    let mut window = window(stick.path(), stick.path());
    window.render().unwrap().save(folder.join("unlock.png")).unwrap();
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Open the drive");
    window.render().unwrap().save(folder.join("open.png")).unwrap();
}

/// A locked folder `Papers`, with this program's window beside it.
fn locked_folder() -> (TempDir, PathBuf, Window) {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("Papers");
    fs::create_dir(&plain).unwrap();
    fs::write(plain.join("Letter.txt"), "hello").unwrap();
    let new = NewVault {
        name: "Papers",
        cipher: Cipher::default(),
        method: NewMethod::Password { password: PASSWORD },
        kdf: KdfParams::MINIMUM,
    };
    let store = folder::store_for(&plain).unwrap();
    let mut vault = Vault::create(&store, &new, &MemoryTrustStore::default(), NOW).unwrap().vault;
    vault.begin_folder_lock().unwrap();
    vault.lock_folder(false, &mut |_| true).unwrap();
    drop(vault);
    let window = window(&plain, dir.path());
    (dir, plain, window)
}

fn ask_to_close(window: &mut Window) {
    let root = egui::ViewportId::ROOT;
    let info = window.input_mut().viewports.get_mut(&root).unwrap();
    info.events.push(egui::ViewportEvent::Close);
    window.run_steps(3);
}

#[test]
fn a_locked_folder_unlocks_and_locks_again() {
    let (_dir, plain, mut window) = locked_folder();
    assert!(!plain.exists());
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Unlock folder");
    window.get_by_label("Papers is unlocked");
    assert_eq!(fs::read_to_string(plain.join("Letter.txt")).unwrap(), "hello");

    fs::write(plain.join("New.txt"), "new").unwrap();
    click(&mut window, "Lock folder");
    window.get_by_label("Papers is locked. 2 files encrypted.");
    assert!(!plain.exists());
}

#[test]
fn removed_files_leave_the_locked_copy_only_after_a_second_click() {
    let (_dir, plain, mut window) = locked_folder();
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Unlock folder");
    fs::remove_file(plain.join("Letter.txt")).unwrap();
    click(&mut window, "Lock folder");
    assert!(plain.exists());
    click(&mut window, "Lock and remove them");
    assert!(!plain.exists());
}

#[test]
fn closing_on_an_unlocked_folder_is_asked_about() {
    let (_dir, _plain, mut window) = locked_folder();
    ask_to_close(&mut window);
    assert!(window.query_by_label("Close and leave it unlocked?").is_none());
    fill(&mut window, "Password", PASSWORD);
    click(&mut window, "Unlock folder");
    ask_to_close(&mut window);
    window.get_by_label("Close and leave it unlocked?");
    click(&mut window, "Go back");
    window.get_by_label("Papers is unlocked");
}

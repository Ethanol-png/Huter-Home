//! Commands for setting up a locked folder, on the "Drive & backups" screen.
//! The work is done in `hu_vault::folder`. Unlocking and locking it again is
//! done by HUTERLOCK, the small program that is put beside the folder.
//!
//! The folder is picked in the system's own dialog and kept here, so that the
//! screen can't name one.

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use hu_vault::{
    Vault, folder,
    travel::{self, LOCK_APP_NAME},
    trust::OsTrustStore,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, ipc::Channel};

use super::drive::{LOCK_AFTER, NewDrive, dialog, lock, now, travel_app};
use crate::answer::{Answer, Problem, work};

/// The folder that was picked, and the vault made for it, until it is locked.
#[derive(Default)]
pub struct FolderLock {
    picked: Mutex<Option<PathBuf>>,
    made: Mutex<Option<(Vault, Instant)>>,
}

/// What the screen shows about a picked folder.
#[derive(Serialize)]
pub struct Chosen {
    path: PathBuf,
    /// Where its encrypted copy goes.
    store: PathBuf,
    name: String,
    files: u64,
    bytes: u64,
    /// Why it can't be locked. Empty when it can.
    reasons: Vec<String>,
    /// The sync app that would copy the unlocked files elsewhere.
    synced_by: Option<&'static str>,
}

fn choose(folder: PathBuf, has_program: bool) -> Answer<Chosen> {
    let store = folder::store_for(&folder)
        .ok_or_else(|| Problem::new("refused", "A whole drive can't be locked."))?;
    let mut reasons = Vec::new();
    let mut look = folder::Look::default();
    if let Some(why) = folder::refusal(&folder) {
        reasons.push(why.to_owned());
    } else if store.exists() {
        reasons.push(format!(
            "It has a locked copy already. Use {LOCK_APP_NAME} beside it to lock and unlock it."
        ));
    } else {
        look = folder::look(&folder);
        reasons.extend(
            look.blockers.iter().take(8).map(|(path, why)| format!("{}: {why}", path.display())),
        );
        if look.blockers.len() > 8 {
            reasons.push(format!("And {} more.", look.blockers.len() - 8));
        }
    }
    if !has_program {
        reasons.push(format!("This version of Hüter comes without {LOCK_APP_NAME}."));
    }
    Ok(Chosen {
        name: folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        files: look.files,
        bytes: look.bytes,
        synced_by: folder::synced_by(&folder),
        reasons,
        store,
        path: folder,
    })
}

/// Lets the person pick the folder to lock. Only reads.
#[tauri::command]
pub async fn folder_lock_pick<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
) -> Answer<Option<Chosen>> {
    let picked = dialog(&window).set_title("Pick the folder to lock").pick_folder().await;
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        let path = picked.path().to_path_buf();
        let chosen = choose(path.clone(), travel_app(&app).is_some())?;
        let state = app.state::<FolderLock>();
        *lock(&state.made) = None;
        *lock(&state.picked) = chosen.reasons.is_empty().then_some(path);
        Ok(Some(chosen))
    })
    .await
}

/// What goes on the recovery card.
#[derive(Serialize)]
pub struct Card {
    name: String,
    recovery_code: String,
    setup_key: Option<String>,
    created: u64,
}

/// Makes the vault beside the picked folder and puts HUTERLOCK there. The
/// folder itself isn't touched: that waits until the card was kept.
#[tauri::command]
pub async fn folder_lock_create<R: Runtime>(app: AppHandle<R>, mut new: NewDrive) -> Answer<Card> {
    work(move || {
        let own = travel_app(&app).ok_or_else(|| {
            Problem::new("no-travel-app", "This version of Hüter comes without HUTERLOCK.")
        })?;
        let state = app.state::<FolderLock>();
        let plain = lock(&state.picked)
            .clone()
            .ok_or_else(|| Problem::new("no-folder", "Pick the folder again."))?;
        // It may have changed since it was picked.
        if let Some(why) = folder::refusal(&plain) {
            return Err(Problem::new("refused", why));
        }
        let (Some(parent), Some(store)) = (plain.parent(), folder::store_for(&plain)) else {
            return Err(Problem::new("refused", "A whole drive can't be locked."));
        };
        new.folder = parent.to_string_lossy().into_owned();
        let name = store.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (mut made, setup_key) = new.make(&app, &name, |store, settings| {
            Vault::create(store, settings, &OsTrustStore, now())
        })?;
        let ready = made
            .vault
            .begin_folder_lock()
            .and_then(|()| travel::put_beside(&own, made.vault.folder()));
        if let Err(err) = ready {
            discard(made.vault);
            return Err(err.into());
        }
        let info = made.vault.info();
        *lock(&state.made) = Some((made.vault, Instant::now()));
        Ok(Card {
            name: info.name,
            recovery_code: made.recovery_code.to_text().to_string(),
            setup_key,
            created: info.created,
        })
    })
    .await
}

/// How the first lock went.
#[derive(Serialize)]
pub struct Locked {
    files: u64,
    /// What is still readable in the folder, and why.
    left: Vec<(PathBuf, String)>,
    /// The program that unlocks it.
    program: PathBuf,
}

/// Encrypts the folder into the new vault and removes it. `progress` gets the
/// number of bytes done.
#[tauri::command]
pub async fn folder_lock_run<R: Runtime>(
    app: AppHandle<R>,
    progress: Channel<u64>,
) -> Answer<Locked> {
    work(move || {
        let state = app.state::<FolderLock>();
        let mut slot = lock(&state.made);
        let program = slot
            .as_ref()
            .filter(|(_, since)| since.elapsed() < LOCK_AFTER)
            .and_then(|(vault, _)| Some(vault.folder().parent()?.join(LOCK_APP_NAME)));
        let (Some((vault, _)), Some(program)) = (slot.as_mut(), program) else {
            *slot = None;
            return Err(Problem::new(
                "locked",
                format!(
                    "That took a while, so the keys were wiped. Open {LOCK_APP_NAME} beside the \
                     folder to lock it."
                ),
            ));
        };
        let mut shown = Instant::now();
        let report = vault.lock_folder(false, &mut |n| {
            if shown.elapsed() > Duration::from_millis(100) {
                shown = Instant::now();
                let _ = progress.send(n);
            }
            true
        })?;
        if report.left.is_empty() {
            *slot = None;
        }
        Ok(Locked { files: report.locked, left: report.left, program })
    })
    .await
}

/// Takes away a vault that nothing was ever locked into. It was made here, a
/// moment ago, and holds no file of anyone's.
fn discard(vault: Vault) {
    if vault.list().is_empty() {
        let store = vault.folder().to_path_buf();
        drop(vault);
        let _ = std::fs::remove_dir_all(store);
    }
}

/// Forgets the picked folder and wipes the new vault's keys. A setup that was
/// given up before anything was locked is taken back.
#[tauri::command]
pub async fn folder_lock_done<R: Runtime>(app: AppHandle<R>) -> Answer<()> {
    // Not on the window's own thread: this waits for a lock that is running.
    work(move || {
        let state = app.state::<FolderLock>();
        *lock(&state.picked) = None;
        if let Some((vault, _)) = lock(&state.made).take() {
            discard(vault);
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::fs;

    use hu_vault::{
        NewMethod, NewVault,
        crypto::{Cipher, kdf::KdfParams},
        trust::MemoryTrustStore,
    };

    use super::*;

    #[test]
    fn only_a_folder_that_can_be_locked_whole_is_offered() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("Papers");
        fs::create_dir(&plain).unwrap();
        fs::write(plain.join("a.txt"), "a").unwrap();
        let chosen = choose(plain.clone(), true).unwrap();
        assert_eq!((chosen.files, chosen.bytes, chosen.reasons.len()), (1, 1, 0));
        assert_eq!(choose(plain.clone(), false).unwrap().reasons.len(), 1);
        fs::create_dir(&chosen.store).unwrap();
        assert_eq!(choose(plain, true).unwrap().reasons.len(), 1);
    }

    #[test]
    fn a_setup_given_up_is_taken_back_only_while_it_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("Papers.huterlock");
        let new = NewVault {
            name: "Papers",
            cipher: Cipher::default(),
            method: NewMethod::Password { password: "otter-lamp-gravel-sunday" },
            kdf: KdfParams::MINIMUM,
        };
        let make = || Vault::create(&store, &new, &MemoryTrustStore::default(), 0).unwrap().vault;
        discard(make());
        assert!(!store.exists());
        let mut vault = make();
        let path = hu_vault::VaultPath::new("a.txt").unwrap();
        vault.add(&path, &b"a"[..], None, false).unwrap();
        discard(vault);
        assert!(store.exists());
    }
}

//! Commands for the "Drive & backups" screen. The work is done in `hu-vault`.
//!
//! Files and folders on this PC are always picked in the system's own dialog,
//! opened from here. The screen never names a path of its own to read from or
//! write to, apart from the folder a vault is in.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hu_vault::{
    AddReport, CheckReport, Entry, Info, Method, NewMethod, NewVault, SecondFactor, Secret,
    VAULT_FOLDER, Vault, VaultError, VaultPath,
    crypto::{
        Cipher,
        authenticator::{ConfirmedSetup, PendingSetup},
        kdf::KdfParams,
        password::{self, Strength},
        pq::{KeyPair, PublicKey},
    },
    drives::{self, PluggedIn},
    loose,
    menu::{self, Choice},
    travel::{self, TravelApp},
    trust::{OsTrustStore, TrustStore},
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, ipc::Channel, path::BaseDirectory};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::answer::{Answer, Problem, work};

/// An open drive locks itself after this long without being used.
pub(super) const LOCK_AFTER: Duration = Duration::from_secs(10 * 60);

/// The open drive, and an authenticator that is being set up.
#[derive(Default)]
pub struct Drives {
    open: Mutex<Option<Open>>,
    pending: Mutex<Option<PendingSetup>>,
    confirmed: Mutex<Option<ConfirmedSetup>>,
}

struct Open {
    vault: Vault,
    last_used: Instant,
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl From<VaultError> for Problem {
    fn from(err: VaultError) -> Self {
        Self::from_error(err.code(), &err)
    }
}

impl From<hu_vault::crypto::CryptoError> for Problem {
    fn from(err: hu_vault::crypto::CryptoError) -> Self {
        VaultError::from(err).into()
    }
}

impl From<hu_vault::crypto::authenticator::CodeError> for Problem {
    fn from(err: hu_vault::crypto::authenticator::CodeError) -> Self {
        VaultError::from(err).into()
    }
}

impl From<std::io::Error> for Problem {
    fn from(err: std::io::Error) -> Self {
        VaultError::from(err).into()
    }
}

/// A file dialog that opens over the app, not in a corner of the screen.
pub(super) fn dialog<R: Runtime>(window: &tauri::Window<R>) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_parent(window)
}

/// The box for saving something that opens the drive at `drive`. Windows would
/// open it where that folder was just picked, so it is started somewhere else.
fn save_elsewhere<R: Runtime>(window: &tauri::Window<R>, drive: &Path) -> rfd::AsyncFileDialog {
    let elsewhere = [dirs::document_dir(), dirs::home_dir()]
        .into_iter()
        .flatten()
        .find(|start| !drives::travels_with(drive, start));
    match elsewhere {
        Some(start) => dialog(window).set_directory(start),
        None => dialog(window),
    }
}

/// Refuses a place where what opens the drive would travel with it.
fn not_with_the_drive(drive: &Path, file: &Path, what: &str) -> Answer<()> {
    if drives::travels_with(drive, file.parent().unwrap_or(file)) {
        return Err(Problem::new(
            "on-the-drive",
            format!(
                "That place is with the drive itself, so whoever gets the drive would get {what} \
                 too. Nothing was saved. Pick somewhere else, such as Documents or another USB stick."
            ),
        ));
    }
    Ok(())
}

/// The two menus: encryption types and ciphers.
#[derive(Serialize)]
pub struct Menus {
    types: &'static [Choice],
    ciphers: &'static [Choice],
}

/// The open drive, as the screen shows it.
#[derive(Serialize)]
pub struct OpenDrive {
    info: Info,
    folder: PathBuf,
    read_only: bool,
    trusted_pc: bool,
    repairs: Vec<&'static str>,
    entries: Vec<Entry>,
}

impl OpenDrive {
    fn of(vault: &Vault) -> Self {
        Self {
            info: vault.info(),
            folder: vault.folder().to_path_buf(),
            read_only: vault.is_read_only(),
            trusted_pc: vault.is_trusted_pc(),
            repairs: vault.repairs(),
            entries: vault.list(),
        }
    }
}

/// Uses the open drive and restarts its lock timer. A drive that turns out to
/// be gone is locked there and then.
fn with_open<R: Runtime, T>(
    app: &AppHandle<R>,
    job: impl FnOnce(&mut Vault) -> Answer<T>,
) -> Answer<T> {
    let drives = app.state::<Drives>();
    let mut slot = lock(&drives.open);
    let open = slot
        .as_mut()
        .ok_or_else(|| Problem::new("locked", "The drive is locked. Open it again."))?;
    let result = job(&mut open.vault);
    open.last_used = Instant::now();
    if !open.vault.folder().exists() {
        *slot = None;
        let _ = app.emit("drive-locked", ());
        return Err(Problem::new("locked", "The drive was unplugged, so it's locked."));
    }
    result
}

fn keep_open<R: Runtime>(app: &AppHandle<R>, vault: Vault) -> OpenDrive {
    let shown = OpenDrive::of(&vault);
    let drives = app.state::<Drives>();
    let had_one = lock(&drives.open).replace(Open { vault, last_used: Instant::now() }).is_some();
    if !had_one {
        let app = app.clone();
        std::thread::spawn(move || lock_when_idle(&app));
    }
    shown
}

fn lock_when_idle<R: Runtime>(app: &AppHandle<R>) {
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let drives = app.state::<Drives>();
        let mut open = lock(&drives.open);
        match open.as_ref() {
            None => return,
            // Also when the stick was pulled out.
            Some(o) if o.last_used.elapsed() >= LOCK_AFTER || !o.vault.folder().exists() => {
                *open = None;
                let _ = app.emit("drive-locked", ());
                return;
            }
            Some(_) => {}
        }
    }
}

/// The choices for both menus.
#[tauri::command]
pub fn drive_menus() -> Menus {
    Menus { types: &menu::TYPES, ciphers: &menu::CIPHERS }
}

/// The USB drives plugged in, with the vaults on them.
#[tauri::command]
pub async fn drive_list() -> Answer<Vec<PluggedIn>> {
    work(|| Ok(drives::plugged_in())).await
}

/// The app that travels on a stick, as shipped with this one. Missing when
/// Hüter was built without it.
pub(super) fn travel_app<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    let name = if cfg!(windows) { "huter-unlock.exe" } else { "huter-unlock" };
    app.path().resolve(name, BaseDirectory::Resource).ok().filter(|path| path.is_file())
}

/// Whether the travelling app is on a stick. Returns nothing when this Hüter
/// has none to put there.
#[tauri::command]
pub async fn drive_travel_app<R: Runtime>(
    app: AppHandle<R>,
    folder: String,
) -> Answer<Option<TravelApp>> {
    work(move || {
        let Some(own) = travel_app(&app) else { return Ok(None) };
        Ok(Some(travel::compare(&own, Path::new(&folder))?))
    })
    .await
}

/// Puts the travelling app on a stick that has an encrypted drive.
#[tauri::command]
pub async fn drive_put_travel_app<R: Runtime>(app: AppHandle<R>, folder: String) -> Answer<()> {
    work(move || {
        let own = travel_app(&app).ok_or_else(|| {
            Problem::new("no-travel-app", "This version of Hüter comes without that app.")
        })?;
        travel::put(&own, Path::new(&folder))?;
        Ok(())
    })
    .await
}

/// Lets the person pick a folder on this PC. Returns it with the vault in it,
/// if there is one.
#[tauri::command]
pub async fn drive_pick_folder<R: Runtime>(window: tauri::Window<R>) -> Answer<Option<Picked>> {
    let picked = dialog(&window).set_title("Pick a folder").pick_folder().await;
    Ok(picked.map(|folder| {
        let path = folder.path().to_path_buf();
        Picked { vault: Vault::inspect(&vault_in(&path)).ok(), path }
    }))
}

/// A folder from the dialog.
#[derive(Serialize)]
pub struct Picked {
    path: PathBuf,
    vault: Option<Info>,
}

/// How hard a new password is to guess.
#[tauri::command]
pub fn drive_password_strength(password: String, name: String) -> Strength {
    password::check(&zeroize::Zeroizing::new(password), &[&name])
}

/// What the authenticator app needs.
#[derive(Serialize, Zeroize, ZeroizeOnDrop)]
pub struct Setup {
    qr_svg: String,
    setup_key: String,
}

/// Starts setting up an authenticator app.
#[tauri::command]
pub fn drive_setup_start(name: String, drives: State<'_, Drives>) -> Answer<Setup> {
    let pending = PendingSetup::new(&name)?;
    let setup = Setup {
        qr_svg: pending.qr_svg().to_string(),
        setup_key: pending.setup_key().to_text().to_string(),
    };
    *lock(&drives.confirmed) = None;
    *lock(&drives.pending) = Some(pending);
    Ok(setup)
}

/// Checks the first code, so that nobody is locked out by a code that was
/// never scanned.
#[tauri::command]
pub fn drive_setup_confirm(code: String, drives: State<'_, Drives>) -> Answer<()> {
    let pending = lock(&drives.pending);
    let pending = pending
        .as_ref()
        .ok_or_else(|| Problem::new("no-setup", "Start the authenticator setup again."))?;
    *lock(&drives.confirmed) = Some(pending.confirm(&code, now())?);
    Ok(())
}

/// A new key file.
#[derive(Serialize)]
pub struct NewKey {
    file: PathBuf,
    public_key: String,
}

/// Makes a post-quantum key file where the person says, but never with the drive
/// at `folder`, which it will open: that would leave only the passphrase. Returns
/// nothing if they close the dialog.
#[tauri::command]
pub async fn drive_make_key<R: Runtime>(
    window: tauri::Window<R>,
    passphrase: String,
    folder: PathBuf,
) -> Answer<Option<NewKey>> {
    if !password::check(&passphrase, &[]).good_enough {
        return Err(VaultError::WeakPassword.into());
    }
    let picked = save_elsewhere(&window, &folder)
        .set_title("Save the key file, but not on the drive it opens")
        .set_file_name("huter-drive-key.txt")
        .save_file()
        .await;
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        let passphrase = zeroize::Zeroizing::new(passphrase);
        let pair = KeyPair::generate();
        let file = picked.path().to_path_buf();
        not_with_the_drive(&folder, &file, "the key file")?;
        write_private(&file, &pair.to_key_file(&passphrase)?)?;
        Ok(Some(NewKey { file, public_key: pair.public_key().to_string() }))
    })
    .await
}

/// Everything the "make a drive" form collects.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct NewDrive {
    pub(super) folder: String,
    name: String,
    #[zeroize(skip)]
    method: Method,
    #[zeroize(skip)]
    cipher: Cipher,
    password: Option<String>,
    public_key: Option<String>,
}

/// A new drive and what goes on its recovery card.
#[derive(Serialize)]
pub struct Made {
    drive: OpenDrive,
    recovery_code: String,
    setup_key: Option<String>,
}

impl NewDrive {
    /// Makes a vault in `folder` inside the chosen place. `make` gets that
    /// folder and the settings. Returns the setup key too, if there is one.
    pub(super) fn make<R: Runtime, T>(
        &self,
        app: &AppHandle<R>,
        folder: &str,
        make: impl FnOnce(&Path, &NewVault<'_>) -> Result<T, VaultError>,
    ) -> Answer<(T, Option<String>)> {
        let drives = app.state::<Drives>();
        let setup = if self.method.needs_authenticator() {
            let setup = lock(&drives.confirmed).clone();
            Some(setup.ok_or_else(|| {
                Problem::new("no-setup", "Set up the authenticator app and type its code first.")
            })?)
        } else {
            None
        };
        let password = self.password.as_deref().unwrap_or("");
        let public_key = if self.method.needs_key_file() {
            Some(PublicKey::parse(self.public_key.as_deref().unwrap_or(""))?)
        } else {
            None
        };
        let method = match (&public_key, &setup) {
            (None, None) => NewMethod::Password { password },
            (None, Some(setup)) => NewMethod::PasswordAuthenticator { password, setup },
            (Some(public_key), None) => NewMethod::PostQuantum { public_key },
            (Some(public_key), Some(setup)) => {
                NewMethod::PostQuantumAuthenticator { public_key, setup }
            }
        };
        let kdf = KdfParams::RECOMMENDED;
        let settings = NewVault { name: &self.name, cipher: self.cipher, method, kdf };
        let made = make(&Path::new(&self.folder).join(folder), &settings)?;
        *lock(&drives.pending) = None;
        *lock(&drives.confirmed) = None;
        Ok((made, setup.map(|s| s.setup_key().to_text().to_string())))
    }
}

/// Makes an encrypted drive. Only adds a folder; nothing is erased.
#[tauri::command]
pub async fn drive_create<R: Runtime>(app: AppHandle<R>, new: NewDrive) -> Answer<Made> {
    work(move || {
        let (made, setup_key) = new.make(&app, VAULT_FOLDER, |folder, settings| {
            Vault::create(folder, settings, &OsTrustStore, now())
        })?;
        Ok(Made {
            recovery_code: made.recovery_code.to_text().to_string(),
            setup_key,
            drive: keep_open(&app, made.vault),
        })
    })
    .await
}

/// Everything the "open a drive" form collects. Which parts are needed
/// depends on the drive.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Unlock {
    folder: String,
    password: Option<String>,
    /// The content of the key file, and the passphrase it needs.
    key_file: Option<String>,
    passphrase: Option<String>,
    recovery_code: Option<String>,
    code: Option<String>,
    setup_key: Option<String>,
    #[serde(default)]
    remember: bool,
}

impl Unlock {
    /// Opens the vault in the folder that was named.
    pub(super) fn open(&self) -> Answer<Vault> {
        let secret = if let Some(code) = &self.recovery_code {
            Secret::RecoveryCode(code)
        } else if let Some(file) = &self.key_file {
            Secret::KeyFile {
                file: file.as_bytes(),
                passphrase: self.passphrase.as_deref().unwrap_or(""),
            }
        } else {
            Secret::Password(self.password.as_deref().unwrap_or(""))
        };
        let second = match (&self.setup_key, &self.code) {
            (Some(key), _) => Some(SecondFactor::SetupKey { key, remember: self.remember }),
            (None, Some(code)) => Some(SecondFactor::Code(code)),
            (None, None) => None,
        };
        let folder = vault_in(Path::new(&self.folder));
        Ok(Vault::unlock(&folder, &secret, second.as_ref(), &OsTrustStore, now())?)
    }
}

/// Opens a drive.
#[tauri::command]
pub async fn drive_unlock<R: Runtime>(app: AppHandle<R>, unlock: Unlock) -> Answer<OpenDrive> {
    work(move || {
        // Lets go of a drive that is still open, so that it can be reopened.
        *lock(&app.state::<Drives>().open) = None;
        Ok(keep_open(&app, unlock.open()?))
    })
    .await
}

/// Whether this PC keeps a drive's setup key, so that a 6-digit code is enough.
#[tauri::command]
pub async fn drive_is_trusted(folder: String) -> Answer<bool> {
    work(move || {
        let info = Vault::inspect(&vault_in(Path::new(&folder)))?;
        Ok(OsTrustStore.load(info.drive_id).is_ok_and(|record| record.is_some()))
    })
    .await
}

/// The open drive, or nothing when it is locked.
#[tauri::command]
pub async fn drive_current(drives: State<'_, Drives>) -> Answer<Option<OpenDrive>> {
    Ok(lock(&drives.open).as_ref().map(|open| OpenDrive::of(&open.vault)))
}

/// Locks the open drive and wipes its keys from memory.
#[tauri::command]
pub async fn drive_lock(drives: State<'_, Drives>) -> Answer<()> {
    *lock(&drives.open) = None;
    Ok(())
}

/// Encrypts files or a folder that the person picks onto the open drive.
/// `progress` gets the number of bytes done.
#[tauri::command]
pub async fn drive_add<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    folder: bool,
    delete_originals: bool,
    progress: Channel<u64>,
) -> Answer<Option<AddReport>> {
    let dialog = dialog(&window).set_title("Pick what to encrypt");
    let picked = if folder {
        dialog.pick_folder().await.map(|folder| vec![folder])
    } else {
        dialog.pick_files().await
    };
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        with_open(&app, |vault| {
            let mut total = AddReport::default();
            for source in picked {
                let before = total.bytes;
                let mut shown = Instant::now();
                let report =
                    vault.add_from_pc(source.path(), None, delete_originals, &mut |n| {
                        if shown.elapsed() > Duration::from_millis(100) {
                            shown = Instant::now();
                            let _ = progress.send(before + n);
                        }
                        true
                    })?;
                total.added += report.added;
                total.bytes += report.bytes;
                total.originals_deleted += report.originals_deleted;
                total.skipped.extend(report.skipped);
            }
            Ok(Some(total))
        })
    })
    .await
}

/// The names of what lies unencrypted beside the open drive, if it is on a
/// USB stick.
#[tauri::command]
pub async fn drive_loose<R: Runtime>(app: AppHandle<R>) -> Answer<Vec<String>> {
    work(move || {
        with_open(&app, |vault| {
            let stick = drives::stick_of(vault.folder());
            Ok(stick.map(|stick| loose::names(&stick)).unwrap_or_default())
        })
    })
    .await
}

/// Moves what lies beside the drive on its stick into it. Each original is
/// removed only after its encrypted copy was read back.
#[tauri::command]
pub async fn drive_move_in<R: Runtime>(
    app: AppHandle<R>,
    progress: Channel<u64>,
) -> Answer<AddReport> {
    work(move || {
        with_open(&app, |vault| {
            if drives::stick_of(vault.folder()).is_none() {
                let text = "That works only for a drive on a USB stick.";
                return Err(Problem::new("not-a-stick", text));
            }
            let mut shown = Instant::now();
            Ok(vault.move_in(&mut |n| {
                if shown.elapsed() > Duration::from_millis(100) {
                    shown = Instant::now();
                    let _ = progress.send(n);
                }
                true
            })?)
        })
    })
    .await
}

/// Stops a decrypted copy from landing on the drive it came from.
pub(super) fn off_the_drive(vault: &Path, into: &Path) -> Answer<()> {
    if drives::lands_on_the_drive(vault, None, into) {
        let text = "Pick a folder on this PC. A copy saved on the drive wouldn't be encrypted.";
        return Err(Problem::new("on-the-drive", text));
    }
    Ok(())
}

/// Decrypts a file or folder into a folder that the person picks. Returns the
/// number of files.
#[tauri::command]
pub async fn drive_copy_out<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    path: VaultPath,
) -> Answer<Option<usize>> {
    let picked = dialog(&window).set_title("Pick where to put it").pick_folder().await;
    let Some(picked) = picked else { return Ok(None) };
    work(move || {
        with_open(&app, |vault| {
            off_the_drive(vault.folder(), picked.path())?;
            Ok(Some(vault.copy_out(&path, picked.path())?.len()))
        })
    })
    .await
}

/// Removes a file or folder from the open drive.
#[tauri::command]
pub async fn drive_remove<R: Runtime>(app: AppHandle<R>, path: VaultPath) -> Answer<()> {
    work(move || with_open(&app, |vault| Ok(vault.remove(&path)?))).await
}

/// Reads every file on the open drive and reports damage.
#[tauri::command]
pub async fn drive_check<R: Runtime>(app: AppHandle<R>) -> Answer<CheckReport> {
    work(move || with_open(&app, |vault| Ok(vault.check()))).await
}

/// Changes the password of the open drive.
#[tauri::command]
pub async fn drive_change_password<R: Runtime>(app: AppHandle<R>, password: String) -> Answer<()> {
    work(move || {
        let password = zeroize::Zeroizing::new(password);
        with_open(&app, |vault| Ok(vault.change_password(&password, KdfParams::RECOMMENDED)?))
    })
    .await
}

/// Makes a new recovery code for the open drive. The old one stops working.
#[tauri::command]
pub async fn drive_new_recovery_code<R: Runtime>(app: AppHandle<R>) -> Answer<String> {
    work(move || with_open(&app, |vault| Ok(vault.new_recovery_code()?.to_text().to_string())))
        .await
}

/// Saves the recovery card as a text file where the person says, but never with
/// the drive at `folder`: the code on it opens the drive on its own.
#[tauri::command]
pub async fn drive_save_card<R: Runtime>(
    window: tauri::Window<R>,
    card: String,
    folder: PathBuf,
) -> Answer<bool> {
    let picked = save_elsewhere(&window, &folder)
        .set_title("Save the recovery card, but not on the drive it opens")
        .set_file_name("huter-recovery-card.txt")
        .save_file()
        .await;
    let Some(picked) = picked else { return Ok(false) };
    work(move || {
        let card = zeroize::Zeroizing::new(card);
        not_with_the_drive(&folder, picked.path(), "its recovery code")?;
        write_private(picked.path(), card.as_bytes())?;
        Ok(true)
    })
    .await
}

/// Accepts a drive as well as the vault folder on it.
fn vault_in(path: &Path) -> PathBuf {
    let inside = path.join(VAULT_FOLDER);
    if inside.is_dir() { inside } else { path.to_path_buf() }
}

/// Writes a file that only this user can read, where the system supports it.
fn write_private(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = fs::File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(content)?;
    file.sync_all()
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_read_as_sentences() {
        let problem = Problem::from(VaultError::WrongSecret);
        assert_eq!(problem.code, "wrong-secret");
        assert_eq!(problem.text, "That password or key doesn't open this drive.");
    }
    /// The browser preview shows the same menus as the app. Run with
    /// `UPDATE_SCHEMAS=1` after changing the words in `hu-vault`.
    #[test]
    fn sample_menus_are_the_real_ones() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web/desktop-ui/src/lib/encryption/menus.sample.json");
        let menus = serde_json::to_string_pretty(&drive_menus()).unwrap() + "\n";
        if std::env::var_os("UPDATE_SCHEMAS").is_some() {
            fs::write(&file, &menus).unwrap();
        }
        assert_eq!(fs::read_to_string(&file).unwrap().replace("\r\n", "\n"), menus);
    }
}

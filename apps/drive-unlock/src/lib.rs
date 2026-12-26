//! The app that travels on an encrypted drive. It opens the drive on a PC
//! that doesn't have Hüter Home: no installation, no administrator rights,
//! nothing left behind apart from the files the person copies out.
//!
//! It only opens drives. Making them, changing passwords and everything else
//! stays in the main app.

mod folder_screen;
mod look;
pub mod places;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use eframe::egui::{self, RichText, Ui};
use hu_vault::{
    Entry, SecondFactor, Secret, Vault, VaultPath, drives,
    folder::{self, FolderState},
    loose,
    trust::{OsTrustStore, TrustStore},
};
use places::Place;
use zeroize::Zeroize;

/// The drive locks itself after this long without being used.
const LOCK_AFTER: Duration = Duration::from_secs(10 * 60);

/// Asks the person for a folder or for files. Swapped out in tests.
pub trait Dialogs {
    /// A folder on this PC.
    fn folder(&self, title: &str) -> Option<PathBuf>;
    /// One or more files on this PC.
    fn files(&self, title: &str) -> Option<Vec<PathBuf>>;
    /// Opens a folder in the file manager.
    fn show(&self, _folder: &Path) {}
}

struct SystemDialogs;

impl Dialogs for SystemDialogs {
    fn folder(&self, title: &str) -> Option<PathBuf> {
        rfd::FileDialog::new().set_title(title).pick_folder()
    }

    fn files(&self, title: &str) -> Option<Vec<PathBuf>> {
        rfd::FileDialog::new().set_title(title).pick_files()
    }

    fn show(&self, folder: &Path) {
        let manager = match std::env::var_os("SystemRoot") {
            Some(windows) if cfg!(windows) => PathBuf::from(windows).join("explorer.exe"),
            _ if cfg!(target_os = "macos") => PathBuf::from("/usr/bin/open"),
            _ => PathBuf::from("xdg-open"),
        };
        // If it doesn't open, the folder is still where the window says.
        let _ = std::process::Command::new(manager).arg(folder).spawn();
    }
}

/// What the person has typed. Wiped as soon as it was used.
#[derive(Default)]
struct Typed {
    password: String,
    code: String,
    setup_key: String,
    recovery_code: String,
    key_file: Option<(String, Vec<u8>)>,
    /// Use the recovery code instead of everything else.
    recovering: bool,
    /// Off by default: this may well be somebody else's PC.
    remember: bool,
}

impl Typed {
    fn wipe(&mut self) {
        self.password.zeroize();
        self.code.zeroize();
        self.setup_key.zeroize();
        self.recovery_code.zeroize();
        if let Some((_, content)) = &mut self.key_file {
            content.zeroize();
        }
        self.key_file = None;
    }
}

impl Drop for Typed {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// How slow work ends.
enum Done {
    Opened(Box<Vault>),
    /// The drive is still open, and this is what to say.
    Worked(Box<Vault>, Result<String, String>),
    /// The folder is locked, and the keys are gone.
    Locked(String),
    /// Files were removed from the folder; locking needs a second click.
    Removals(Box<Vault>, u64),
    /// The drive stays shut. What was typed comes back, to be corrected.
    Refused {
        code: &'static str,
        text: String,
        typed: Typed,
    },
}

/// Which screen is showing.
enum Step {
    Pick,
    Unlock(Place),
    Open {
        folder: String,
        entries: Vec<Entry>,
    },
    /// A locked folder, with its vault open or forgotten.
    Folder(Place),
}

/// The whole app.
pub struct UnlockApp {
    places: Vec<Place>,
    step: Step,
    typed: Typed,
    /// Whether this PC keeps the setup key, so that a 6-digit code will do.
    trusted: bool,
    vault: Option<Box<Vault>>,
    /// The stick the chosen drive is on, if it is on one.
    stick: Option<PathBuf>,
    /// The names of what lies unencrypted beside it there.
    beside: Vec<String>,
    /// Whether moving that in was asked for and waits for a second click.
    moving: bool,
    last_used: Instant,
    working: Option<(Receiver<Done>, &'static str)>,
    said: Option<Result<String, String>>,
    /// How many removed files locking waits to be told about.
    removals: Option<u64>,
    /// Whether closing was asked for while a folder is unlocked.
    closing: bool,
    /// Whether closing was confirmed.
    close: bool,
    dialogs: Box<dyn Dialogs>,
}

impl UnlockApp {
    /// The app as people see it.
    pub fn new(ctx: &egui::Context, places: Vec<Place>) -> Self {
        Self::with_dialogs(ctx, places, Box::new(SystemDialogs))
    }

    /// The app with other dialogs, for tests.
    pub fn with_dialogs(
        ctx: &egui::Context,
        places: Vec<Place>,
        dialogs: Box<dyn Dialogs>,
    ) -> Self {
        look::apply(ctx);
        let mut app = Self {
            places,
            step: Step::Pick,
            typed: Typed::default(),
            trusted: false,
            vault: None,
            stick: None,
            beside: Vec::new(),
            moving: false,
            last_used: Instant::now(),
            working: None,
            said: None,
            removals: None,
            closing: false,
            close: false,
            dialogs,
        };
        if let [only] = &app.places[..] {
            let only = only.clone();
            app.go_to(only);
        }
        app
    }

    /// Whether something is still being worked on.
    pub fn is_busy(&self) -> bool {
        self.working.is_some()
    }

    fn go_to(&mut self, place: Place) {
        self.said = None;
        self.trusted = place.info.method.needs_authenticator()
            && OsTrustStore.load(place.info.drive_id).is_ok_and(|record| record.is_some());
        self.stick = place.stick.clone();
        self.step = Step::Unlock(place);
    }

    fn lock(&mut self, why: &str) {
        self.vault = None;
        self.typed = Typed::default();
        self.beside.clear();
        self.moving = false;
        self.removals = None;
        self.step = Step::Pick;
        self.places = places::nearby();
        self.said = Some(Ok(why.to_owned()));
    }

    fn start(
        &mut self,
        ctx: &egui::Context,
        what: &'static str,
        job: impl FnOnce() -> Done + Send + 'static,
    ) {
        let (send, receive) = channel();
        let ctx = ctx.clone();
        self.said = None;
        self.working = Some((receive, what));
        thread::spawn(move || {
            let _ = send.send(job());
            ctx.request_repaint();
        });
    }

    /// Runs a job on the open drive, away from the window.
    fn with_vault(
        &mut self,
        ctx: &egui::Context,
        what: &'static str,
        job: impl FnOnce(&mut Vault) -> hu_vault::Result<String> + Send + 'static,
    ) {
        let Some(mut vault) = self.vault.take() else { return };
        self.start(ctx, what, move || {
            let result = job(&mut vault).map_err(|err| sentence(&err.to_string()));
            Done::Worked(vault, result)
        });
    }

    fn unlock(&mut self, ctx: &egui::Context) {
        let Step::Unlock(place) = &self.step else { return };
        let folder = place.folder.clone();
        let method = place.info.method;
        let what = if place.locks.is_some() { "Checking…" } else { "Opening the drive…" };
        let trusted = self.trusted;
        let typed = std::mem::take(&mut self.typed);
        self.typed.recovering = typed.recovering;
        self.typed.remember = typed.remember;
        self.start(ctx, what, move || {
            let secret = if typed.recovering {
                Secret::RecoveryCode(&typed.recovery_code)
            } else if method.needs_key_file() {
                let file = typed.key_file.as_ref().map_or(&[][..], |(_, content)| content);
                Secret::KeyFile { file, passphrase: &typed.password }
            } else {
                Secret::Password(&typed.password)
            };
            let second = if typed.recovering || !method.needs_authenticator() {
                None
            } else if trusted {
                Some(SecondFactor::Code(&typed.code))
            } else {
                Some(SecondFactor::SetupKey { key: &typed.setup_key, remember: typed.remember })
            };
            let opened = Vault::unlock(&folder, &secret, second.as_ref(), &OsTrustStore, now());
            match opened {
                Ok(vault) => Done::Opened(Box::new(vault)),
                Err(err) => {
                    Done::Refused { code: err.code(), text: sentence(&err.to_string()), typed }
                }
            }
        });
    }

    /// Picks up finished work.
    fn catch_up(&mut self, ctx: &egui::Context) {
        let Some((receive, _)) = &self.working else { return };
        let done = match receive.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Done::Refused {
                code: "stopped",
                text: "That stopped unexpectedly. Open the drive again.".into(),
                typed: Typed::default(),
            },
        };
        self.working = None;
        self.last_used = Instant::now();
        let folder = match &mut self.step {
            Step::Open { folder, .. } => std::mem::take(folder),
            _ => String::new(),
        };
        match done {
            Done::Opened(vault) if matches!(&self.step, Step::Unlock(p) if p.locks.is_some()) => {
                self.typed = Typed::default();
                self.open_folder(ctx, vault);
            }
            Done::Opened(vault) => {
                self.typed = Typed::default();
                self.step = Step::Open { folder, entries: vault.list() };
                self.vault = Some(vault);
                self.look_beside();
            }
            Done::Worked(vault, result) if matches!(self.step, Step::Folder(_)) => {
                self.said = Some(result);
                self.vault = Some(vault);
            }
            Done::Locked(text) => self.lock(&text),
            Done::Removals(vault, count) => {
                self.removals = Some(count);
                self.vault = Some(vault);
            }
            Done::Worked(vault, result) => {
                self.said = Some(result);
                self.step = Step::Open { folder, entries: vault.list() };
                self.vault = Some(vault);
                self.look_beside();
            }
            Done::Refused { code, text, mut typed } => {
                typed.code.zeroize();
                self.typed = typed;
                if code == "new-pc" {
                    self.trusted = false;
                }
                if matches!(self.step, Step::Open { .. } | Step::Folder(_)) {
                    self.lock("");
                }
                self.said = Some(Err(text));
            }
        }
    }

    fn look_beside(&mut self) {
        self.beside = self.stick.as_deref().map(loose::names).unwrap_or_default();
    }

    fn lock_if_idle_or_gone(&mut self) {
        // What was typed for a stick that is gone isn't kept either.
        let folder = match (&self.vault, &self.step) {
            (Some(vault), _) => vault.folder(),
            (None, Step::Unlock(place)) if self.working.is_none() => &place.folder,
            _ => return,
        };
        if !folder.exists() {
            self.lock("The drive was unplugged, so it's locked.");
        } else if self.vault.is_some() && self.last_used.elapsed() >= LOCK_AFTER {
            if let Step::Folder(place) = &self.step {
                // Encrypting it again without a click could surprise someone
                // with the folder open. Only the keys are dropped.
                let name = place.info.name.clone();
                let still = folder::state(&place.folder) != FolderState::Locked;
                self.lock(&if still {
                    format!("{name} is still unlocked. Open it here again to lock it.")
                } else {
                    String::new()
                });
            } else {
                self.lock("The drive locked itself because it wasn't used for 10 minutes.");
            }
        }
    }

    fn pick(&mut self, ui: &mut Ui) {
        look::card(ui, |ui| {
            let folders = self.places.iter().any(|p| p.locks.is_some());
            ui.heading(if folders { "Hüter Lock" } else { "Open an encrypted drive" });
            if self.places.is_empty() {
                ui.label("There is no encrypted drive next to this app or on another USB drive.");
            }
            for place in self.places.clone() {
                if ui.add(look::main_button(&folder_screen::button(&place))).clicked() {
                    self.go_to(place);
                }
            }
            if ui.button("Look in another folder").clicked()
                && let Some(folder) =
                    self.dialogs.folder("Pick the drive or its Huter Drive folder")
            {
                match places::at(&folder) {
                    Some(place) => self.go_to(place),
                    None => self.said = Some(Err("There is no encrypted drive there.".into())),
                }
            }
            self.say(ui);
        });
    }

    fn unlock_form(&mut self, ui: &mut Ui) {
        let Step::Unlock(place) = &self.step else { return };
        let method = place.info.method;
        let busy = self.is_busy();
        let title = folder_screen::button(place);
        let go = match &place.locks {
            Some(_) if folder::state(&place.folder) == FolderState::Locked => "Unlock folder",
            Some(_) => "Continue",
            None => "Open the drive",
        };
        look::card(ui, |ui| {
            ui.heading(title);
            let mut enter = false;
            ui.add_enabled_ui(!busy, |ui| {
                if self.typed.recovering {
                    enter |= field(ui, "Recovery code", &mut self.typed.recovery_code, false);
                    hint(ui, "It's on your recovery card.");
                } else {
                    if method.needs_key_file() {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Pick the key file").clicked() {
                                self.pick_key_file();
                            }
                            if let Some((name, _)) = &self.typed.key_file {
                                ui.label(name);
                            }
                        });
                    }
                    let label =
                        if method.needs_key_file() { "Passphrase for the key file" } else { "Password" };
                    enter |= field(ui, label, &mut self.typed.password, true);
                    if method.needs_authenticator() && self.trusted {
                        enter |= field(
                            ui,
                            "6-digit code from your authenticator app",
                            &mut self.typed.code,
                            false,
                        );
                    } else if method.needs_authenticator() {
                        enter |= field(ui, "Setup key", &mut self.typed.setup_key, false);
                        hint(
                            ui,
                            "This PC hasn't opened the drive before, so a 6-digit code isn't enough. \
                             The setup key is on your recovery card.",
                        );
                        ui.checkbox(
                            &mut self.typed.remember,
                            "Remember this PC. Only do this on your own.",
                        );
                    }
                }
            });
            self.say(ui);
            ui.horizontal_wrapped(|ui| {
                let open = ui.add_enabled(!busy, look::main_button(go));
                if (open.clicked() || enter) && !busy {
                    self.unlock(ui.ctx());
                }
                if ui.add_enabled(!busy, egui::Button::new("Back")).clicked() {
                    self.typed = Typed::default();
                    self.said = None;
                    self.places = places::nearby();
                    self.step = Step::Pick;
                }
                let other = if self.typed.recovering {
                    "Don't use the recovery code"
                } else {
                    "Use the recovery code"
                };
                if ui.add_enabled(!busy, egui::Button::new(other)).clicked() {
                    self.typed.recovering = !self.typed.recovering;
                    self.said = None;
                }
            });
        });
    }

    fn pick_key_file(&mut self) {
        let Some(file) = self.dialogs.files("Pick the key file").and_then(|f| f.into_iter().next())
        else {
            return;
        };
        // A key file is a few hundred bytes. Anything large is a mistake.
        let small = fs::metadata(&file).is_ok_and(|m| m.len() <= 100_000);
        match fs::read(&file) {
            Ok(content) if small => {
                let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.typed.key_file = Some((name, content));
                self.said = None;
            }
            _ => self.said = Some(Err("That file isn't a key file.".into())),
        }
    }

    fn browser(&mut self, ui: &mut Ui) {
        let Step::Open { folder, entries } = &self.step else { return };
        let (folder, rows) = (folder.clone(), in_folder(entries, folder));
        let busy = self.is_busy();
        let read_only = self.vault.as_ref().is_some_and(|v| v.is_read_only());
        let mut go_to = None;
        look::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!busy, look::main_button("Lock the drive")).clicked() {
                    self.lock("The drive is locked. You can unplug it now.");
                }
                if ui.add_enabled(!busy && !read_only, egui::Button::new("Add files")).clicked()
                    && let Some(files) = self.dialogs.files("Pick files to encrypt")
                {
                    self.add(ui.ctx(), files, &folder);
                }
                if ui.add_enabled(!busy && !read_only, egui::Button::new("Add a folder")).clicked()
                    && let Some(source) = self.dialogs.folder("Pick a folder to encrypt")
                {
                    self.add(ui.ctx(), vec![source], &folder);
                }
            });
            self.say(ui);
            if !self.beside.is_empty() && !read_only {
                self.offer_to_move(ui, busy);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if folder.is_empty() {
                    ui.strong("All files");
                } else {
                    if ui.button("Up").clicked() {
                        go_to = Some(folder.rsplit_once('/').map_or("", |(up, _)| up).to_owned());
                    }
                    ui.strong(&folder);
                }
            });
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                if rows.is_empty() {
                    hint(ui, "Nothing here yet.");
                }
                for row in rows {
                    ui.horizontal(|ui| {
                        let copy = egui::Button::new("Copy out");
                        let copy = ui.add_enabled(!busy, copy);
                        copy.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                !busy,
                                format!("Copy out {}", row.name),
                            )
                        });
                        if copy.clicked() {
                            self.copy_out(ui.ctx(), &row.path);
                        }
                        if row.folder {
                            if ui.button(&row.name).clicked() {
                                go_to = Some(row.path.clone());
                            }
                        } else {
                            ui.label(&row.name);
                            ui.label(RichText::new(size(row.size)).color(look::TEXT_2).small());
                        }
                    });
                }
            });
        });
        if let (Some(to), Step::Open { folder, .. }) = (go_to, &mut self.step) {
            *folder = to;
            self.last_used = Instant::now();
        }
    }

    /// Says what lies unencrypted on the stick, and moves it in after a
    /// second click.
    fn offer_to_move(&mut self, ui: &mut Ui, busy: bool) {
        ui.separator();
        ui.colored_label(
            look::DANGER_TEXT,
            format!(
                "Not everything on this stick is encrypted: {}. Anyone who has the stick can read it.",
                named(&self.beside)
            ),
        );
        if !self.moving {
            if ui.add_enabled(!busy, egui::Button::new("Move into the drive…")).clicked() {
                self.moving = true;
            }
            return;
        }
        hint(
            ui,
            "Each file is encrypted into the drive, read back, and only then removed from the \
             stick. Special software can sometimes bring deleted files back from a USB stick, so \
             treat what was on it as possibly seen.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!busy, look::main_button("Move into the drive")).clicked() {
                self.move_in(ui.ctx());
            }
            if ui.add_enabled(!busy, egui::Button::new("Not now")).clicked() {
                self.moving = false;
            }
        });
    }

    fn move_in(&mut self, ctx: &egui::Context) {
        self.moving = false;
        self.with_vault(ctx, "Moving them in…", |vault| {
            let report = vault.move_in(&mut |_| true)?;
            let mut text =
                format!("{} moved into the encrypted drive.", files(report.originals_deleted));
            for (path, why) in report.skipped {
                text.push_str(&format!("\nStill on the stick: {} ({why})", path.display()));
            }
            Ok(text)
        });
    }

    fn add(&mut self, ctx: &egui::Context, sources: Vec<PathBuf>, folder: &str) {
        let into = VaultPath::new(folder).ok();
        self.with_vault(ctx, "Encrypting…", move |vault| {
            let (mut added, mut skipped) = (0, Vec::new());
            for source in sources {
                let report = vault.add_from_pc(&source, into.as_ref(), false, &mut |_| true)?;
                added += report.added;
                skipped.extend(report.skipped);
            }
            let mut text = format!("{} encrypted onto the drive.", files(added));
            for (path, why) in skipped {
                text.push_str(&format!("\nLeft out: {} ({why})", path.display()));
            }
            Ok(text)
        });
    }

    fn copy_out(&mut self, ctx: &egui::Context, path: &str) {
        let Ok(path) = VaultPath::new(path) else { return };
        let Some(into) = self.dialogs.folder("Pick where to put it") else { return };
        let Some(vault) = &self.vault else { return };
        if drives::lands_on_the_drive(vault.folder(), self.stick.as_deref(), &into) {
            let why = "Pick a folder on this PC. A copy saved on the drive wouldn't be encrypted.";
            self.said = Some(Err(why.into()));
            return;
        }
        self.with_vault(ctx, "Copying out…", move |vault| {
            let written = vault.copy_out(&path, &into)?;
            Ok(format!(
                "{} copied out. The copy on this PC isn't encrypted, so delete it when you're done \
                 on somebody else's PC.",
                files(written.len() as u64)
            ))
        });
    }

    fn say(&self, ui: &mut Ui) {
        if let Some((_, what)) = &self.working {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(*what);
            });
        }
        match &self.said {
            Some(Ok(text)) if !text.is_empty() => {
                ui.label(text);
            }
            Some(Err(text)) => {
                ui.colored_label(look::DANGER_TEXT, text);
            }
            _ => {}
        }
    }
}

impl eframe::App for UnlockApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.catch_up(ui.ctx());
        self.lock_if_idle_or_gone();
        self.watch_closing(ui.ctx());
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("page").show(ui, |ui| match self.step {
                _ if self.closing => self.ask_to_close(ui),
                Step::Folder(_) => self.folder_screen(ui),
                Step::Pick => self.pick(ui),
                Step::Unlock(_) => self.unlock_form(ui),
                Step::Open { .. } => self.browser(ui),
            });
        });
        if !matches!(self.step, Step::Pick) {
            // Notices a stick that was pulled out while nothing is clicked.
            ui.ctx().request_repaint_after(Duration::from_secs(2));
        }
    }
}

/// A labelled text box. Returns whether Enter was pressed in it.
fn field(ui: &mut Ui, label: &str, text: &mut String, secret: bool) -> bool {
    let label = ui.strong(label);
    let edit = egui::TextEdit::singleline(text)
        .password(secret)
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(12, 9));
    let response = ui.add(edit).labelled_by(label.id);
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(look::TEXT_2).small());
}

struct Row {
    path: String,
    name: String,
    folder: bool,
    size: u64,
}

/// What is directly in a folder, folders first. `""` is the top.
fn in_folder(entries: &[Entry], folder: &str) -> Vec<Row> {
    let start = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    let mut rows: BTreeMap<(bool, String), Row> = BTreeMap::new();
    for entry in entries {
        let Some(name) = entry.path.as_str().strip_prefix(&start) else { continue };
        if name.contains('/') {
            continue; // Its folder has an entry of its own.
        }
        rows.insert(
            (!entry.folder, name.to_lowercase() + name),
            Row {
                path: entry.path.to_string(),
                name: name.to_owned(),
                folder: entry.folder,
                size: entry.size,
            },
        );
    }
    rows.into_values().collect()
}

/// Such as `Photos, notes.txt and 3 more`.
fn named(names: &[String]) -> String {
    let shown = names.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", ");
    match names.len().checked_sub(3) {
        Some(more) if more > 0 => format!("{shown} and {more} more"),
        _ => shown,
    }
}

fn files(count: u64) -> String {
    if count == 1 { "1 file".into() } else { format!("{count} files") }
}

fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["bytes", "KB", "MB", "GB"] {
        if value < 1000.0 {
            let digits = usize::from(unit != "bytes" && value < 100.0);
            return format!("{value:.digits$} {unit}");
        }
        value /= 1000.0;
    }
    format!("{value:.1} TB")
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", chars.as_str().trim_end_matches('.'))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

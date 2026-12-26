//! The window beside a locked folder: unlock it, and lock it again.

use std::path::Path;

use eframe::egui::{self, Ui};
use hu_vault::{
    Vault, VaultError,
    folder::{self, FolderState},
};

use crate::{Done, Step, UnlockApp, files, hint, look, places::Place, sentence};

/// What the button and the heading say for a place.
pub(crate) fn button(place: &Place) -> String {
    let name = &place.info.name;
    match &place.locks {
        None => format!("Open {name}"),
        Some(_) => match folder::state(&place.folder) {
            FolderState::Locked => format!("Unlock {name}"),
            FolderState::Unlocked => format!("Lock {name}"),
            FolderState::Partial => format!("Finish with {name}"),
        },
    }
}

impl UnlockApp {
    /// The password was right. A locked folder is unlocked at once, since that
    /// is what was clicked; otherwise the person picks what happens.
    pub(crate) fn open_folder(&mut self, ctx: &egui::Context, vault: Box<Vault>) {
        let Step::Unlock(place) = &self.step else { return };
        let place = place.clone();
        let locked = folder::state(&place.folder) == FolderState::Locked;
        self.step = Step::Folder(place);
        self.vault = Some(vault);
        if locked {
            self.unlock_folder(ctx);
        }
    }

    fn unlock_folder(&mut self, ctx: &egui::Context) {
        self.with_vault(ctx, "Unlocking…", |vault| {
            let report = vault.unlock_folder(&mut |_| true)?;
            let mut text = format!("{} written out.", files(report.restored));
            if report.kept > 0 {
                text.push_str(&format!(
                    "\n{} already there had changed, and stayed as they were.",
                    files(report.kept)
                ));
            }
            for (path, why) in report.failed {
                text.push_str(&format!("\nNot written out: {path} ({why})"));
            }
            Ok(text)
        });
    }

    fn lock_folder(&mut self, ctx: &egui::Context, allow_removals: bool) {
        self.removals = None;
        let Some(mut vault) = self.vault.take() else { return };
        self.start(ctx, "Locking…", move || {
            match vault.lock_folder(allow_removals, &mut |_| true) {
                Ok(report) if report.left.is_empty() => Done::Locked(format!(
                    "{} is locked. {} encrypted.",
                    vault.info().name,
                    files(report.locked)
                )),
                Ok(report) => {
                    let mut text = String::from(
                        "Not everything is locked. Close what uses these and \
                                             lock again:",
                    );
                    for (path, why) in report.left.iter().take(8) {
                        text.push_str(&format!("\n{} ({why})", path.display()));
                    }
                    Done::Worked(vault, Err(text))
                }
                Err(VaultError::WouldRemove(count)) => Done::Removals(vault, count),
                Err(err) => Done::Worked(vault, Err(sentence(&err.to_string()))),
            }
        });
    }

    pub(crate) fn folder_screen(&mut self, ui: &mut Ui) {
        let Step::Folder(place) = &self.step else { return };
        let name = place.info.name.clone();
        let Some(plain) = place.locks.clone() else { return };
        let state = folder::state(&place.folder);
        let busy = self.is_busy();
        look::card(ui, |ui| {
            ui.heading(match state {
                FolderState::Locked => format!("{name} is locked"),
                FolderState::Unlocked => format!("{name} is unlocked"),
                FolderState::Partial => format!("{name} is only partly locked"),
            });
            hint(ui, &plain.display().to_string());
            if state != FolderState::Locked {
                ui.label("Anyone at this PC can read its files until you lock it.");
            }
            self.say(ui);
            if let Some(count) = self.removals {
                ui.colored_label(
                    look::DANGER_TEXT,
                    format!(
                        "You removed or renamed {} since unlocking. Locking removes them from the \
                         encrypted copy too, for good.",
                        files(count)
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!busy, look::main_button("Lock and remove them")).clicked() {
                        self.lock_folder(ui.ctx(), true);
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Not now")).clicked() {
                        self.removals = None;
                    }
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!busy, look::main_button("Lock folder")).clicked() {
                    self.lock_folder(ui.ctx(), false);
                }
                if state == FolderState::Partial
                    && ui.add_enabled(!busy, egui::Button::new("Finish unlocking")).clicked()
                {
                    self.unlock_folder(ui.ctx());
                }
                if state != FolderState::Locked && ui.button("Open folder").clicked() {
                    self.dialogs.show(&plain);
                }
            });
        });
    }

    /// The first locked folder here that can be read right now.
    fn readable(&self) -> Option<&Path> {
        let chosen = match &self.step {
            Step::Folder(place) | Step::Unlock(place) => Some(place),
            _ => None,
        };
        self.places
            .iter()
            .chain(chosen)
            .find(|p| p.locks.is_some() && folder::state(&p.folder) != FolderState::Locked)
            .and_then(|p| p.locks.as_deref())
    }

    /// Holds the window open while work runs, and asks before leaving a folder
    /// unlocked.
    pub(crate) fn watch_closing(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.close {
            return;
        }
        let working = self.working.is_some();
        if working || self.readable().is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = !working;
        }
    }

    pub(crate) fn ask_to_close(&mut self, ui: &mut Ui) {
        let Some(plain) = self.readable().map(Path::to_path_buf) else {
            self.closing = false;
            return;
        };
        look::card(ui, |ui| {
            ui.heading("Close and leave it unlocked?");
            ui.label(format!("Anyone at this PC can read {} until you lock it.", plain.display()));
            ui.horizontal_wrapped(|ui| {
                if ui.add(look::main_button("Go back")).clicked() {
                    self.closing = false;
                }
                if ui.button("Close anyway").clicked() {
                    self.close = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

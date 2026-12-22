//! Opens the encrypted drive this program lies on, without installing
//! anything.
#![cfg_attr(windows, windows_subsystem = "windows")]

use drive_unlock::{UnlockApp, places};
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Open Hüter Drive")
            .with_inner_size([620.0, 600.0])
            .with_min_inner_size([420.0, 380.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Open Hüter Drive",
        options,
        Box::new(|setup| Ok(Box::new(UnlockApp::new(&setup.egui_ctx, places::nearby())))),
    )
}

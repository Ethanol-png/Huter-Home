//! Opens the encrypted drive this program lies on, without installing
//! anything.
#![cfg_attr(windows, windows_subsystem = "windows")]

use drive_unlock::{UnlockApp, places};
use eframe::egui;

/// Hüter Home's icon, for the title bar and the taskbar.
const ICON: &[u8] = include_bytes!("../../desktop/icons/128x128@2x.png");

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Open Hüter Drive")
        .with_inner_size([620.0, 600.0])
        .with_min_inner_size([420.0, 380.0]);
    // Without one, the window would show the toolkit's own.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Open Hüter Drive",
        options,
        Box::new(|setup| Ok(Box::new(UnlockApp::new(&setup.egui_ctx, places::nearby())))),
    )
}

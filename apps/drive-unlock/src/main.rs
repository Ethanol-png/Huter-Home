//! Opens the encrypted drive or locked folder this program lies beside,
//! without installing anything.
#![cfg_attr(windows, windows_subsystem = "windows")]

use drive_unlock::{UnlockApp, places};
use eframe::egui;

/// Hüter Home's icon, for the title bar and the taskbar.
const ICON: &[u8] = include_bytes!("../../desktop/icons/128x128@2x.png");

fn main() -> eframe::Result {
    let places = places::nearby();
    // Beside a locked folder it goes by another name.
    let title =
        if places.iter().any(|p| p.locks.is_some()) { "Hüter Lock" } else { "Open Hüter Drive" };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([620.0, 600.0])
        .with_min_inner_size([420.0, 380.0]);
    // Without one, the window would show the toolkit's own.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        title,
        options,
        Box::new(|setup| Ok(Box::new(UnlockApp::new(&setup.egui_ctx, places)))),
    )
}

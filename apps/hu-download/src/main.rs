//! Downloads the newest Hüter Home from its GitHub releases, checks the
//! signature and starts the installer.
#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui;
use hu_download::{DownloadApp, GitHub};

/// Hüter Home's icon, for the title bar and the taskbar.
const ICON: &[u8] = include_bytes!("../../desktop/icons/128x128@2x.png");

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Download Hüter Home")
        .with_inner_size([560.0, 420.0])
        .with_min_inner_size([420.0, 340.0]);
    // Without one, the window would show the toolkit's own.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Download Hüter Home",
        options,
        Box::new(|setup| Ok(Box::new(DownloadApp::new(&setup.egui_ctx, GitHub::default())))),
    )
}

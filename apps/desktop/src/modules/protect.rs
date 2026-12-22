//! The security checkup. Its results come with the dashboard.

use crate::jobs::background;

/// Opens the page of Windows' Settings app that belongs to a check. The screen
/// names the check; the address comes from a fixed list.
#[tauri::command]
pub async fn open_settings(check: String) -> Result<(), String> {
    let page = hu_checkup::settings_page(&check).ok_or("Windows has no settings page for this.")?;
    if !cfg!(windows) {
        return Err("This only works on Windows.".to_owned());
    }
    background(move || {
        open::that_detached(page)
            .map_err(|error| format!("Windows didn't open its settings: {error}"))
    })
    .await
}

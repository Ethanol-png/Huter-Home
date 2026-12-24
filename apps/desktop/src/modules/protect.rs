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

/// Where the browser extension is described. It is in no browser store yet.
const GUARD_PAGE: &str = "https://github.com/Ethanol-png/Huter-Home/blob/main/extension/README.md";

/// Opens the page about Hüter Guard in the browser. The screen names no address.
#[tauri::command]
pub async fn guard_open() -> Result<(), String> {
    background(|| {
        open::that_detached(GUARD_PAGE)
            .map_err(|error| format!("The page didn't open in your browser: {error}"))
    })
    .await
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_guard_page_is_the_readme_of_the_extension_here() {
        let path =
            super::GUARD_PAGE.strip_prefix("https://github.com/Ethanol-png/Huter-Home/blob/main/");
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(here.join(path.expect("a page of this project")).is_file());
    }
}

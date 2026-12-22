//! Apps with a newer version. Updating one is `fixes::change_make` with
//! `app.update`.

use hu_app_updates::{Update, Winget as _};
use hu_core::Catalog;

use super::fixes::Trouble;
use crate::fixes;
use crate::jobs::background;

/// Takes a few seconds the first time.
#[tauri::command]
pub async fn updates_list(language: String) -> Result<Vec<Update>, Trouble> {
    let work = move || {
        let catalog = Catalog::load(&language).map_err(|error| error.to_string())?;
        Ok(fixes::app_updates().updates().map_err(|problem| Trouble::new(&problem, &catalog)))
    };
    background(work).await?
}

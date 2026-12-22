use hu_core::{Catalog, Dashboard};
use tauri::State;

use crate::checks::Checks;

/// Runs every check and returns the overview. It only reads.
#[tauri::command]
pub async fn dashboard(language: String, checks: State<'_, Checks>) -> Result<Dashboard, String> {
    let checks = checks.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = Catalog::load(&language).map_err(|e| e.to_string())?;
        Ok(Dashboard::new(checks.run(), &catalog))
    })
    .await
    .map_err(|e| e.to_string())?
}

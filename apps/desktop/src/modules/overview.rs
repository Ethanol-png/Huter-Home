use hu_core::{Catalog, Dashboard};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::checks::Checks;
use crate::modules::router::Routers;

/// Runs every check and returns the overview. It only reads.
#[tauri::command]
pub async fn dashboard<R: Runtime>(
    app: AppHandle<R>,
    language: String,
    checks: State<'_, Checks>,
) -> Result<Dashboard, String> {
    let checks = checks.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = Catalog::load(&language).map_err(|e| e.to_string())?;
        let router = app.state::<Routers>().check();
        Ok(Dashboard::new(checks.run_with(router.as_slice()), &catalog))
    })
    .await
    .map_err(|e| e.to_string())?
}

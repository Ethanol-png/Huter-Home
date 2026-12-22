//! The app permissions part of the "Privacy" screen. It only reads.

use hu_checkup::Permission;

use crate::answer::{Answer, work};

/// Which apps Windows lets use the camera, the microphone and so on.
#[tauri::command]
pub async fn app_permissions() -> Answer<Vec<Permission>> {
    work(|| Ok(hu_checkup::app_permissions(&*hu_sysinfo::probe::this_pc()))).await
}

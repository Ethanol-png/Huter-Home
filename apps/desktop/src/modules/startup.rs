//! What starts with Windows.

use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoRecord, UndoSupport};
use hu_sysinfo::startup::{Source, Startup, change, list_this_pc, readable_name};
use serde_json::json;

use crate::folders;
use crate::jobs::background;

#[tauri::command]
pub async fn startup_items() -> Result<Startup, String> {
    background(read).await
}

fn read() -> Result<Startup, String> {
    list_this_pc().map_err(|error| format!("Hüter can't read what starts with Windows: {error}"))
}

/// Switches one of the person's own startup items off or on, and returns the
/// new list.
#[tauri::command]
pub async fn startup_switch(
    source: Source,
    name: String,
    enabled: bool,
) -> Result<Startup, String> {
    background(move || {
        let failed = |error: change::ChangeError| format!("Nothing was changed: {error}.");
        let changes = folders::changes()?;
        let before = change::before(source, &name).map_err(failed)?;
        let (fix, text) = if enabled {
            ("fix.startup.switch-on", "clean.done.startup-on")
        } else {
            ("fix.startup.switch-off", "clean.done.startup-off")
        };
        let fix = Fix::new(fix, ActionGroup::StartupAndApps, Risk::Low, UndoSupport::Full);
        // The record comes first, so that a crash in between leaves a way back.
        changes
            .list
            .add(UndoRecord::new(
                new_id(),
                &fix,
                "clean.startup",
                TextRef::new(text).with("app", readable_name(&name)),
                serde_json::to_value(&before).map_err(|error| error.to_string())?,
                json!({ "enabled": enabled }),
            ))
            .map_err(|error| {
                format!(
                    "Nothing was changed, because Hüter can't write down how to undo it: {error}"
                )
            })?;
        change::set_enabled(&before, enabled).map_err(failed)?;
        read()
    })
    .await
}

/// Two changes can't be made in the same nanosecond by hand.
fn new_id() -> String {
    format!("{:x}", time::OffsetDateTime::now_utc().unix_timestamp_nanos())
}

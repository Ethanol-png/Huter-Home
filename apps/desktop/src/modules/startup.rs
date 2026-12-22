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
        switch(source, &name, enabled)?;
        read()
    })
    .await
}

/// Writes down how to undo it, then switches the item. Returns the id of that
/// line in the list of changes.
pub fn switch(source: Source, name: &str, enabled: bool) -> Result<String, String> {
    let failed = |error: change::ChangeError| format!("Nothing was changed: {error}.");
    let changes = folders::changes()?;
    let before = change::before(source, name).map_err(failed)?;
    let (fix, text) = if enabled {
        ("fix.startup.switch-on", "clean.done.startup-on")
    } else {
        ("fix.startup.switch-off", "clean.done.startup-off")
    };
    let fix = Fix::new(fix, ActionGroup::StartupAndApps, Risk::Low, UndoSupport::Full);
    let id = folders::new_change_id();
    let record = UndoRecord::new(
        id.clone(),
        &fix,
        "clean.startup",
        TextRef::new(text).with("app", readable_name(name)),
        serde_json::to_value(&before).map_err(|error| error.to_string())?,
        json!({ "enabled": enabled }),
    );
    changes
        .make(record, || change::set_enabled(&before, enabled).map_err(|error| error.to_string()))
        .map_err(|error| format!("Nothing was changed: {error}."))?;
    Ok(id)
}

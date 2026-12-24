//! What this PC is made of, and how its parts are doing. Everything here only
//! reads.

use hu_sysinfo::about::{self, About};
use hu_sysinfo::battery::{self, Battery};
use hu_sysinfo::crashes::{self, Crashes};
use hu_sysinfo::devices::{self, DeviceProblem, Driver};
use hu_sysinfo::drives::card::{self, Card};
use hu_sysinfo::probe::{self, ReadError};
use serde::Serialize;

use crate::folders;
use crate::jobs::background;

fn unread(what: &str) -> impl Fn(ReadError) -> String {
    move |error| format!("Windows doesn't show Hüter {what}: {error}.")
}

#[tauri::command]
pub async fn pc_drives() -> Result<Vec<Card>, String> {
    background(|| {
        card::cards(&*probe::this_pc(), folders::drive_history().as_ref())
            .map_err(unread("the drives"))
    })
    .await
}

/// `None` if the PC has no battery.
#[tauri::command]
pub async fn pc_battery() -> Result<Option<Battery>, String> {
    background(|| battery::read(&*probe::this_pc()).map_err(unread("the battery"))).await
}

#[tauri::command]
pub async fn pc_about() -> Result<About, String> {
    background(|| about::read(&*probe::this_pc()).map_err(unread("what this PC is"))).await
}

/// Restarts nobody asked for, in the last 30 days. An error is "couldn't tell".
#[tauri::command]
pub async fn pc_crashes() -> Result<Crashes, String> {
    background(|| crashes::read(&*probe::this_pc()).map_err(unread("the crash history"))).await
}

/// Its own command, so that the number only leaves Windows when asked for.
#[tauri::command]
pub async fn pc_serial_number() -> Result<Option<String>, String> {
    background(|| about::serial_number(&*probe::this_pc()).map_err(unread("the serial number")))
        .await
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Devices {
    pub problems: Vec<DeviceProblem>,
    pub drivers: Vec<Driver>,
}

#[tauri::command]
pub async fn pc_devices() -> Result<Devices, String> {
    background(|| {
        let probe = probe::this_pc();
        let failed = unread("the drivers");
        Ok(Devices {
            problems: devices::problems(&*probe).map_err(&failed)?,
            drivers: devices::drivers(&*probe).map_err(&failed)?,
        })
    })
    .await
}

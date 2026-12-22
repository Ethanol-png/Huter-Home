//! Switching the user's own startup items off and on.
//!
//! This writes the same switch as Windows' Task Manager, so the item itself
//! stays where it is and Windows' own screens show the new state. Items for
//! every user of the PC need the Hüter service, which comes later.

use serde::{Deserialize, Serialize};

use super::Source;

/// What to put back to undo a change. Belongs in `UndoRecord::before`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub source: Source,
    pub name: String,
    /// The switch as it was. `None` if Windows had no entry yet.
    pub switch: Option<Vec<u8>>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    #[error("this item belongs to every user of the PC, so it needs administrator rights")]
    NeedsAdmin,
    #[error("there is no such startup item any more")]
    Gone,
    #[error("this only works on Windows")]
    Unsupported,
    #[error("Windows refused the change: {0}")]
    Failed(String),
}

/// Twelve bytes: on or off, then for "off" the time it was switched off.
#[cfg_attr(not(windows), allow(dead_code))]
fn switch(enabled: bool, now: std::time::SystemTime) -> Vec<u8> {
    let mut bytes = vec![if enabled { 2 } else { 3 }, 0, 0, 0];
    let time = if enabled { 0 } else { file_time(now) };
    bytes.extend(time.to_le_bytes());
    bytes
}

/// Windows counts 100-nanosecond steps from 1601.
fn file_time(time: std::time::SystemTime) -> u64 {
    const SECONDS_1601_TO_1970: u64 = 11_644_473_600;
    let since_1970 = time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (since_1970.as_secs() + SECONDS_1601_TO_1970) * 10_000_000
        + u64::from(since_1970.subsec_nanos()) / 100
}

/// Reads the switch of an item. Changes nothing.
#[cfg(windows)]
pub fn before(source: Source, name: &str) -> Result<Before, ChangeError> {
    if source.needs_admin() {
        return Err(ChangeError::NeedsAdmin);
    }
    let probe = crate::probe::this_pc();
    let unreadable = |error: crate::ReadError| ChangeError::Failed(error.to_string());
    let startup = super::list(&*probe, &super::tasks::startup_folders()).map_err(unreadable)?;
    if !startup.items.iter().any(|item| item.source == source && item.name == name) {
        return Err(ChangeError::Gone);
    }
    let path = source.switch_key().ok_or(ChangeError::Unsupported)?;
    // Without knowing the old switch there would be no way back, so an error
    // here stops the change.
    let switch = match probe.value(source.hive(), path, name).map_err(unreadable)? {
        None => None,
        Some(crate::Value::Bytes(bytes)) => Some(bytes),
        Some(other) => return Err(ChangeError::Failed(format!("the switch is {other:?}"))),
    };
    Ok(Before { source, name: name.to_owned(), switch })
}

/// Switches an item on or off. Taking [`Before`] makes sure that the caller
/// has what [`undo`] needs, and can store it first.
#[cfg(windows)]
pub fn set_enabled(before: &Before, enabled: bool) -> Result<(), ChangeError> {
    if before.source.needs_admin() {
        return Err(ChangeError::NeedsAdmin);
    }
    let bytes = switch(enabled, std::time::SystemTime::now());
    open(before.source)?
        .set_bytes(&before.name, windows_registry::Type::Bytes, &bytes)
        .map_err(failed)
}

/// Puts the switch back exactly as it was.
#[cfg(windows)]
pub fn undo(before: &Before) -> Result<(), ChangeError> {
    if before.source.needs_admin() {
        return Err(ChangeError::NeedsAdmin);
    }
    let key = open(before.source)?;
    match &before.switch {
        Some(bytes) => key.set_bytes(&before.name, windows_registry::Type::Bytes, bytes),
        None => key.remove_value(&before.name),
    }
    .map_err(failed)
}

#[cfg(windows)]
fn open(source: Source) -> Result<windows_registry::Key, ChangeError> {
    let path = source.switch_key().ok_or(ChangeError::Unsupported)?;
    windows_registry::CURRENT_USER.create(path).map_err(failed)
}

#[cfg(windows)]
fn failed(error: windows::core::Error) -> ChangeError {
    ChangeError::Failed(error.to_string())
}

#[cfg(not(windows))]
pub fn before(_: Source, _: &str) -> Result<Before, ChangeError> {
    Err(ChangeError::Unsupported)
}

#[cfg(not(windows))]
pub fn set_enabled(_: &Before, _: bool) -> Result<(), ChangeError> {
    Err(ChangeError::Unsupported)
}

#[cfg(not(windows))]
pub fn undo(_: &Before) -> Result<(), ChangeError> {
    Err(ChangeError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn the_switch_matches_what_task_manager_writes() {
        assert_eq!(switch(true, UNIX_EPOCH), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let off = switch(false, UNIX_EPOCH + Duration::from_secs(1));
        assert_eq!(off[..4], [3, 0, 0, 0]);
        let time = u64::from_le_bytes(off[4..].try_into().unwrap());
        assert_eq!(time, 116_444_736_010_000_000);
    }

    #[cfg(windows)]
    #[test]
    fn an_item_goes_off_and_comes_back() {
        use crate::startup::{Folders, Item, list};
        const NAME: &str = "HueterStartupTest";
        let run =
            windows_registry::CURRENT_USER.create(Source::UserRun.run_key().unwrap()).unwrap();
        run.set_string(NAME, r"C:\Windows\System32\cmd.exe /c exit").unwrap();
        let find = || -> Option<Item> {
            let startup = list(&*crate::probe::this_pc(), &Folders::default()).unwrap();
            startup.items.into_iter().find(|item| item.name == NAME)
        };
        assert!(find().unwrap().enabled);
        let old = before(Source::UserRun, NAME).unwrap();
        assert_eq!(old.switch, None);
        assert!(find().unwrap().enabled);
        set_enabled(&old, false).unwrap();
        assert!(!find().unwrap().enabled);
        undo(&old).unwrap();
        assert!(find().unwrap().enabled);

        run.remove_value(NAME).unwrap();
        assert!(matches!(before(Source::UserRun, NAME), Err(ChangeError::Gone)));
        assert!(matches!(before(Source::PcRun, NAME), Err(ChangeError::NeedsAdmin)));
    }
}

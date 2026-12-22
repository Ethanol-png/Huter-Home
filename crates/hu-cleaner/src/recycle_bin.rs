//! The recycle bin. Windows empties it for good, so it can't go through the
//! holding area: it's never ticked for the user, and the screen says so.

use std::io;

use serde::Serialize;

use crate::os;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct RecycleBin {
    pub items: u64,
    pub bytes: u64,
}

/// What the bin holds on all drives. Reads only.
pub fn look() -> io::Result<RecycleBin> {
    let (items, bytes) = os::recycle_bin_size()?;
    Ok(RecycleBin { items, bytes })
}

/// Empties the bin on all drives. This can't be undone.
pub fn empty_for_good() -> io::Result<()> {
    if look()?.items == 0 {
        // Windows reports an error for an empty bin.
        return Ok(());
    }
    os::empty_recycle_bin()
}

use std::sync::Arc;

#[cfg(windows)]
use windows::ThisPc;

use crate::Dns;

/// This PC's DNS settings. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Dns> {
    Arc::new(ThisPc)
}

#[cfg(windows)]
#[path = "windows.rs"]
mod windows;

#[cfg(not(windows))]
struct ThisPc;

#[cfg(not(windows))]
impl Dns for ThisPc {
    fn adapters(&self) -> Result<Vec<crate::Adapter>, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn set(&self, _: &crate::Adapter) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn can_encrypt(&self) -> bool {
        false
    }
}

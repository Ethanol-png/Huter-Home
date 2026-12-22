use std::sync::Arc;

#[cfg(windows)]
use crate::windows::ThisPc;

use crate::Winget;

/// winget on this PC. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Winget> {
    Arc::new(ThisPc)
}

#[cfg(not(windows))]
struct ThisPc;

#[cfg(not(windows))]
impl Winget for ThisPc {
    fn updates(&self) -> Result<Vec<crate::Update>, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn install(&self, _: &str, _: &mut dyn FnMut(crate::Progress)) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
}

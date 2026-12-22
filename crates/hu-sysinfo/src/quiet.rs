//! Is this a bad moment to disturb the person? Scans and messages wait while a
//! game, a film or a presentation fills the screen.

use crate::probe::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Game,
    /// A film, a video call or any other app that fills the screen.
    FullScreen,
    Presentation,
}

/// `None` means go ahead. Takes well under a millisecond, so it can be asked
/// again and again.
#[cfg(windows)]
#[allow(unsafe_code)] // One call into Windows, explained at the block.
pub fn busy() -> Read<Option<Busy>> {
    use windows::Win32::UI::Shell::{
        QUNS_APP, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };
    // SAFETY: takes nothing and returns a number.
    let state = unsafe { SHQueryUserNotificationState() }.map_err(crate::probe::failure)?;
    Ok(match state {
        QUNS_RUNNING_D3D_FULL_SCREEN => Some(Busy::Game),
        QUNS_BUSY | QUNS_APP => Some(Busy::FullScreen),
        QUNS_PRESENTATION_MODE => Some(Busy::Presentation),
        _ => None,
    })
}

#[cfg(not(windows))]
pub fn busy() -> Read<Option<Busy>> {
    Err(crate::probe::ReadError::Unsupported)
}

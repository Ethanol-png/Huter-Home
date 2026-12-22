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

/// Lowers this thread's claim on the processor and the drives until the value is
/// dropped, so that long work doesn't get in the person's way. Does nothing
/// outside Windows.
#[must_use]
pub fn in_background() -> Background {
    Background::begin()
}

pub struct Background(
    /// Not sendable: the setting belongs to the thread that made it.
    std::marker::PhantomData<*const ()>,
);

#[cfg(windows)]
#[allow(unsafe_code)] // Two calls into Windows, explained at the blocks.
mod priority {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
        THREAD_MODE_BACKGROUND_END,
    };

    pub(super) fn set(background: bool) {
        let mode =
            if background { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_MODE_BACKGROUND_END };
        // SAFETY: the pseudo-handle of the current thread needs no closing, and
        // Windows refuses a mode that doesn't apply.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), mode) };
    }
}

impl Background {
    fn begin() -> Self {
        #[cfg(windows)]
        priority::set(true);
        Self(std::marker::PhantomData)
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        #[cfg(windows)]
        priority::set(false);
    }
}

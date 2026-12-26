//! Starting the installer. Windows' `ShellExecuteW` is used because it can ask
//! for an administrator, which the installer needs.

use std::path::Path;

use crate::Trouble;

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn installer(path: &Path, arguments: &str) -> Result<(), Trouble> {
    use std::os::windows::ffi::OsStrExt as _;

    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let wide = |text: &std::ffi::OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
    let file = wide(path.as_os_str());
    let arguments = wide(arguments.as_ref());
    // Sound: both texts end in a zero and live until the call returns, the
    // other pointers may be null, and no window owns the call.
    let answer = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR(arguments.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Its documentation: more than 32 means it started.
    if answer.0 as usize > 32 { Ok(()) } else { Err(Trouble::NotStarted) }
}

#[cfg(not(windows))]
pub fn installer(_: &Path, _: &str) -> Result<(), Trouble> {
    Err(Trouble::NotStarted)
}

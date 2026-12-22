//! Windows' own prompt for an administrator's permission.
#![allow(unsafe_code)]

use std::os::windows::io::{FromRawHandle as _, OwnedHandle};

use hu_fix::Problem;
use windows::Win32::Foundation::{ERROR_CANCELLED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_NO_CONSOLE, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};

use crate::message::Ticket;

/// Starts `hueterd.exe approve <ticket>` as administrator, which makes Windows
/// ask, and waits for it to end.
pub async fn ask_administrator(ticket: Ticket) -> Result<(), Problem> {
    tokio::task::spawn_blocking(move || run(&ticket))
        .await
        .unwrap_or_else(|_| Err(Problem::failed("the prompt didn't appear")))
}

fn run(ticket: &Ticket) -> Result<(), Problem> {
    // The service is installed next to the app, in a folder that only
    // administrators can change.
    let service = std::env::current_exe().map_err(Problem::failed)?.with_file_name("hueterd.exe");
    let file = HSTRING::from(service.as_path());
    let parameters = HSTRING::from(format!("approve {ticket}"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_NO_CONSOLE,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: every pointer in `info` outlives the call.
    if let Err(error) = unsafe { ShellExecuteExW(&mut info) } {
        return Err(if error.code() == ERROR_CANCELLED.to_hresult() {
            Problem::NotApproved
        } else {
            Problem::failed(error)
        });
    }
    // SAFETY: the flag above makes Windows hand us the process. It is closed once,
    // when `process` goes away.
    unsafe {
        let process = info.hProcess;
        let _process = OwnedHandle::from_raw_handle(process.0);
        let mut code = 1;
        if WaitForSingleObject(process, 30_000) == WAIT_OBJECT_0 {
            GetExitCodeProcess(process, &mut code).map_err(Problem::failed)?;
        }
        if code == 0 { Ok(()) } else { Err(Problem::NotApproved) }
    }
}

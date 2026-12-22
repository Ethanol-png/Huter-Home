//! Access lists and owners.
#![allow(unsafe_code)]

use std::io;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_KERNEL_OBJECT, SE_OBJECT_TYPE,
};
use windows::Win32::Security::{
    IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::core::HSTRING;

/// An owner and an access list, written in Windows' own notation (SDDL).
pub struct Security(PSECURITY_DESCRIPTOR);

// SAFETY: it is a block of memory that nobody changes after it was made.
unsafe impl Send for Security {}
// SAFETY: as above.
unsafe impl Sync for Security {}

impl Security {
    pub fn parse(sddl: &str) -> io::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the string outlives the call, and Windows sets `descriptor` to
        // memory that belongs to us, which `drop` frees.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        Ok(Self(descriptor))
    }

    /// For functions that create something. The result must not outlive `self`.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for Security {
    fn drop(&mut self) {
        // SAFETY: Windows allocated it with LocalAlloc, and nothing else frees it.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// Whether the system or the administrators own a pipe. Windows lets nobody
/// else make them the owner, so a program can't pretend.
pub fn pipe_is_trusted(pipe: HANDLE) -> io::Result<bool> {
    is_trusted(pipe, SE_KERNEL_OBJECT)
}

pub fn is_trusted(object: HANDLE, kind: SE_OBJECT_TYPE) -> io::Result<bool> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the handle is open. Windows points `owner` into `descriptor`, which
    // stays alive until it is freed below.
    unsafe {
        let result = GetSecurityInfo(
            object,
            kind,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut descriptor),
        );
        if result != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(result.0 as i32));
        }
        let trusted = IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool();
        LocalFree(Some(HLOCAL(descriptor.0)));
        Ok(trusted)
    }
}

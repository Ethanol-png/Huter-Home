//! Whether a program's maker signed it.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signature {
    /// Signed, unchanged since, and Windows trusts the signer.
    Valid,
    /// Nobody signed it, or it was changed afterwards.
    Missing,
    /// Couldn't be checked. Says nothing about the program.
    Unknown,
}

#[cfg(windows)]
pub fn check(path: &Path) -> Signature {
    windows::check(path)
}

#[cfg(not(windows))]
pub fn check(_: &Path) -> Signature {
    Signature::Unknown
}

#[cfg(windows)]
mod windows {
    #![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

    use std::os::windows::ffi::OsStrExt as _;
    use std::path::Path;

    use windows::Win32::Foundation::{
        HWND, TRUST_E_BAD_DIGEST, TRUST_E_EXPLICIT_DISTRUST, TRUST_E_NOSIGNATURE,
        TRUST_E_PROVIDER_UNKNOWN, TRUST_E_SUBJECT_FORM_UNKNOWN,
    };
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE, WinVerifyTrust,
    };
    use windows::core::{HRESULT, PCWSTR};

    use super::Signature;

    pub(super) fn check(path: &Path) -> Signature {
        if !path.is_file() {
            return Signature::Unknown;
        }
        match HRESULT(verify(path)) {
            HRESULT(0) => Signature::Valid,
            // Windows' own programs are signed in a separate list, not in the
            // file, and are never reported as unsigned here.
            TRUST_E_NOSIGNATURE if is_in_windows(path) => Signature::Unknown,
            TRUST_E_NOSIGNATURE
            | TRUST_E_BAD_DIGEST
            | TRUST_E_EXPLICIT_DISTRUST
            | TRUST_E_SUBJECT_FORM_UNKNOWN => Signature::Missing,
            TRUST_E_PROVIDER_UNKNOWN => Signature::Unknown,
            // Such as an expired certificate: signed, but not trusted now.
            _ => Signature::Unknown,
        }
    }

    fn is_in_windows(path: &Path) -> bool {
        let Some(windows) = std::env::var_os("SystemRoot") else { return true };
        let lower = |path: &std::ffi::OsStr| path.to_string_lossy().to_lowercase();
        lower(path.as_os_str()).starts_with(&format!(r"{}\", lower(&windows)))
    }

    /// Asks Windows, without going online.
    fn verify(path: &Path) -> i32 {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(path.as_ptr()),
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: every pointer is to a value above that outlives both calls,
        // the sizes are theirs, and the second call frees what the first one
        // allocated. No window is shown.
        unsafe {
            let nobody = HWND(usize::MAX as *mut _);
            let result = WinVerifyTrust(nobody, &mut action, (&raw mut data).cast());
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrust(nobody, &mut action, (&raw mut data).cast());
            result
        }
    }
}

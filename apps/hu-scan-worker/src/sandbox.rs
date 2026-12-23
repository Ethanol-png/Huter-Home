//! Gives up rights before the first byte from outside is read.
//!
//! | System | What the worker can't do any more |
//! | --- | --- |
//! | Windows | Change the person's files, settings or other programs (low integrity). Start programs, or use more than 2 GB of memory (job). |
//! | Linux | Open any file or connection (Landlock, where the kernel has it). Write files, or start programs. |
//! | macOS | Put anything into files. |
//!
//! On Windows a worker that a file has taken over could still read files. The
//! installer tells Windows Firewall to give it no network, so it has no way of
//! its own to send them anywhere.

use std::io;

/// Room for the rules, the largest file and what the rules need to unpack it.
#[cfg(windows)]
const MEMORY: usize = 2 << 30;

#[cfg(windows)]
pub fn enter() -> io::Result<()> {
    windows::enter().map_err(io::Error::from)
}

#[cfg(unix)]
pub fn enter() -> io::Result<()> {
    use rustix::process::{Resource, Rlimit, setrlimit};

    let none = || Rlimit { current: Some(0), maximum: Some(0) };
    // No dumps of file contents, and no file can grow. Pipes still work.
    setrlimit(Resource::Core, none())?;
    setrlimit(Resource::Fsize, none())?;
    #[cfg(target_os = "linux")]
    landlock().map_err(io::Error::other)?;
    Ok(())
}

/// Denies every kind of file and network access this kernel can deny.
#[cfg(target_os = "linux")]
fn landlock() -> Result<(), landlock::RulesetError> {
    use landlock::{ABI, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, Scope};

    Ruleset::default()
        .handle_access(AccessFs::from_all(ABI::V5))?
        .handle_access(AccessNet::from_all(ABI::V5))?
        .scope(Scope::from_all(ABI::V6))?
        .create()?
        .restrict_self()?;
    Ok(())
}

#[cfg(windows)]
mod windows {
    #![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

    use std::ffi::c_void;
    use std::mem::{size_of, size_of_val};

    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        AllocateAndInitializeSid, FreeSid, GetLengthSid, PSID, SECURITY_MANDATORY_LABEL_AUTHORITY,
        SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_MANDATORY_LABEL,
        TOKEN_QUERY, TokenIntegrityLevel,
    };
    use windows::Win32::System::Diagnostics::Debug::{
        SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_PRIORITY_CLASS,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::Win32::System::SystemServices::{SE_GROUP_INTEGRITY, SECURITY_MANDATORY_LOW_RID};
    use windows::Win32::System::Threading::{
        BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, OpenProcessToken,
    };
    use windows::core::Result;

    pub(super) fn enter() -> Result<()> {
        // No "this program has stopped working" window when a file breaks it.
        // SAFETY: only changes this process's error mode.
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
        limit_resources()?;
        lower_integrity()
    }

    fn limit_resources() -> Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PRIORITY_CLASS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        // Only this process: it can't start another one.
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS.0;
        limits.ProcessMemoryLimit = super::MEMORY;
        // SAFETY: `limits` is the structure that this information class takes
        // and its size is passed along. The job handle stays open on purpose:
        // it lives exactly as long as this process.
        unsafe {
            let job = CreateJobObjectW(None, None)?;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast::<c_void>(),
                size_of_val(&limits) as u32,
            )?;
            AssignProcessToJobObject(job, GetCurrentProcess())
        }
    }

    fn lower_integrity() -> Result<()> {
        // SAFETY: the token and the SID are released exactly once, after their
        // last use. `label` points at the SID while both are alive, and the
        // length covers the structure and the SID, as the documentation asks.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT | TOKEN_QUERY, &mut token)?;
            let mut sid = PSID::default();
            let made = AllocateAndInitializeSid(
                &SECURITY_MANDATORY_LABEL_AUTHORITY,
                1,
                SECURITY_MANDATORY_LOW_RID as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                &mut sid,
            );
            let result = made.and_then(|()| {
                let label = TOKEN_MANDATORY_LABEL {
                    Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: SE_GROUP_INTEGRITY as u32 },
                };
                let length = size_of::<TOKEN_MANDATORY_LABEL>() as u32 + GetLengthSid(sid);
                let set = SetTokenInformation(
                    token,
                    TokenIntegrityLevel,
                    (&raw const label).cast::<c_void>(),
                    length,
                );
                FreeSid(sid);
                set
            });
            let _ = CloseHandle(token);
            result
        }
    }
}

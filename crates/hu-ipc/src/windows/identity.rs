//! Asks Windows who is on the other end of a pipe.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, IsWellKnownSid, RevertToSelf, SID_AND_ATTRIBUTES,
    TOKEN_ELEVATION, TOKEN_GROUPS, TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER,
    TokenElevation, TokenGroups, TokenSessionId, TokenUser, WinBuiltinAdministratorsSid,
};
use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
use windows::Win32::System::RemoteDesktop::WTSQueryUserToken;
use windows::Win32::System::SystemServices::{SE_GROUP_ENABLED, SE_GROUP_USE_FOR_DENY_ONLY};
use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

use crate::caller::{Caller, Rights};

/// Who sent the last message that was read from this pipe.
pub fn of_pipe(pipe: HANDLE) -> io::Result<Caller> {
    let token = Token::of_pipe(pipe)?;
    let administrator = token.administrator()?;
    let rights = match administrator {
        Some(true) if token.is_elevated()? => Rights::Elevated,
        Some(_) => Rights::Administrator,
        None => Rights::Standard,
    };
    // Without an answer the caller counts as someone else.
    let signed_in = token.is_the_signed_in_user().unwrap_or(false);
    Ok(Caller { rights, signed_in })
}

struct Token(OwnedHandle);

impl Token {
    fn of_pipe(pipe: HANDLE) -> io::Result<Self> {
        let mut token = HANDLE::default();
        // SAFETY: the pipe is open. This thread takes on the caller's identity
        // only until RevertToSelf, with nothing in between but opening the token.
        let opened = unsafe {
            ImpersonateNamedPipeClient(pipe)?;
            // `true`: open it with the service's rights, not the caller's.
            let opened = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token);
            if RevertToSelf().is_err() {
                // The thread would go on as someone else.
                std::process::abort();
            }
            opened
        };
        opened?;
        // SAFETY: Windows just opened it for us, and nothing else closes it.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(token.0) }))
    }

    /// The user signed in to a session. Only the system may ask this.
    fn of_session(session: u32) -> io::Result<Self> {
        let mut token = HANDLE::default();
        // SAFETY: Windows sets `token` to a handle that belongs to us.
        unsafe {
            WTSQueryUserToken(session, &mut token)?;
            Ok(Self(OwnedHandle::from_raw_handle(token.0)))
        }
    }

    /// Reads a piece of information of unknown size. The result is aligned for
    /// any of Windows' structures.
    fn read(&self, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
        let token = HANDLE(self.0.as_raw_handle());
        let mut size = 0;
        // SAFETY: without a buffer Windows only says how large one has to be.
        // This "fails" by design; the second call reports real failures.
        let _ = unsafe { GetTokenInformation(token, class, None, 0, &mut size) };
        let mut buffer = vec![0_u64; (size as usize).div_ceil(8).max(1)];
        // SAFETY: the buffer is at least `size` bytes long. Windows wants to hear
        // exactly that size, even where there is more room.
        unsafe {
            let start = buffer.as_mut_ptr().cast::<c_void>();
            GetTokenInformation(token, class, Some(start), size, &mut size)?;
        }
        Ok(buffer)
    }

    fn is_elevated(&self) -> io::Result<bool> {
        let buffer = self.read(TokenElevation)?;
        // SAFETY: Windows filled the buffer with this structure.
        let elevation = unsafe { &*buffer.as_ptr().cast::<TOKEN_ELEVATION>() };
        Ok(elevation.TokenIsElevated != 0)
    }

    /// `None` if the user isn't in the administrators group. `Some(false)` if
    /// they are, but Windows has taken those rights from this program.
    fn administrator(&self) -> io::Result<Option<bool>> {
        let buffer = self.read(TokenGroups)?;
        // SAFETY: Windows filled the buffer with this structure, which ends in as
        // many groups as `GroupCount` says. The ids point into the same buffer.
        unsafe {
            let groups = buffer.as_ptr().cast::<TOKEN_GROUPS>();
            let first = (&raw const (*groups).Groups).cast::<SID_AND_ATTRIBUTES>();
            let groups = std::slice::from_raw_parts(first, (*groups).GroupCount as usize);
            Ok(groups
                .iter()
                .find(|group| IsWellKnownSid(group.Sid, WinBuiltinAdministratorsSid).as_bool())
                .map(|group| {
                    group.Attributes & SE_GROUP_ENABLED as u32 != 0
                        && group.Attributes & SE_GROUP_USE_FOR_DENY_ONLY as u32 == 0
                }))
        }
    }

    fn is_the_signed_in_user(&self) -> io::Result<bool> {
        let buffer = self.read(TokenSessionId)?;
        // SAFETY: Windows filled the buffer with one u32.
        let session = unsafe { *buffer.as_ptr().cast::<u32>() };
        let (caller, signed_in) = (self.read(TokenUser)?, Self::of_session(session)?);
        let signed_in = signed_in.read(TokenUser)?;
        // SAFETY: Windows filled both buffers with this structure. The ids point
        // into the same buffers.
        unsafe {
            let caller = &*caller.as_ptr().cast::<TOKEN_USER>();
            let signed_in = &*signed_in.as_ptr().cast::<TOKEN_USER>();
            Ok(EqualSid(caller.User.Sid, signed_in.User.Sid).is_ok())
        }
    }
}

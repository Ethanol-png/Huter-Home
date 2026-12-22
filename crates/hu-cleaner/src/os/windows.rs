//! Windows. Files are moved through an open handle, so what is moved is
//! exactly what was checked, even if a folder on the way is swapped meanwhile.
#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::ffi::OsString;
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::mem::{offset_of, size_of};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
    ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, ERROR_USER_MAPPED_FILE, GENERIC_READ,
    GetLastError, HANDLE, NO_ERROR, SetLastError, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAGS_AND_ATTRIBUTES, FILE_ID_INFO,
    FILE_INFO_BY_HANDLE_CLASS, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FileDispositionInfoEx, FileIdInfo, FileRenameInfo,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetCompressedFileSizeW, GetDiskFreeSpaceExW,
    GetFileInformationByHandleEx, GetFinalPathNameByHandleW, INVALID_FILE_SIZE,
    SetFileInformationByHandle,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_ProgramData, FOLDERID_ProgramFiles,
    FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_Videos,
    FOLDERID_Windows, KF_FLAG_DONT_VERIFY, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    SHEmptyRecycleBinW, SHGetKnownFolderPath, SHQUERYRBINFO, SHQueryRecycleBinW,
};
use windows::core::{GUID, PCWSTR};

use crate::guard::{CheckedFile, Fingerprint, SkipReason};
use crate::locations::Locations;

pub(crate) fn locations() -> Locations {
    let all = |ids: &[&GUID]| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = ids.iter().filter_map(|id| known_folder(id)).collect();
        found.sort();
        found.dedup();
        found
    };
    Locations {
        local_app_data: known_folder(&FOLDERID_LocalAppData),
        roaming_app_data: known_folder(&FOLDERID_RoamingAppData),
        program_data: known_folder(&FOLDERID_ProgramData),
        windows: known_folder(&FOLDERID_Windows),
        program_files: all(&[
            &FOLDERID_ProgramFiles,
            &FOLDERID_ProgramFilesX64,
            &FOLDERID_ProgramFilesX86,
        ]),
        personal: all(&[
            &FOLDERID_Desktop,
            &FOLDERID_Documents,
            &FOLDERID_Downloads,
            &FOLDERID_Music,
            &FOLDERID_Pictures,
            &FOLDERID_Videos,
        ]),
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows returns a null-terminated string that we copy and then
    // free exactly once, as the documentation asks.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.0.cast()));
        path.is_absolute().then_some(path)
    }
}

/// Symbolic links, junctions, mount points and every other reparse point.
pub(crate) fn is_link(metadata: &Metadata) -> bool {
    has(metadata, FILE_ATTRIBUTE_REPARSE_POINT)
}

/// Opening such a file would download it.
pub(crate) fn is_cloud_only(metadata: &Metadata) -> bool {
    has(metadata, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        || has(metadata, FILE_ATTRIBUTE_RECALL_ON_OPEN)
        || has(metadata, FILE_ATTRIBUTE_OFFLINE)
}

fn has(metadata: &Metadata, flag: FILE_FLAGS_AND_ATTRIBUTES) -> bool {
    metadata.file_attributes() & flag.0 != 0
}

pub(crate) fn means_in_use(error: &io::Error) -> bool {
    [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION, ERROR_USER_MAPPED_FILE]
        .iter()
        .any(|code| error.raw_os_error() == Some(code.0 as i32))
}

/// Whether another program has the file open. A missing file isn't held open.
pub(crate) fn is_held_open(path: &Path) -> bool {
    OpenOptions::new().read(true).share_mode(0).open(path).is_err_and(|error| means_in_use(&error))
}

pub(crate) fn size_on_disk(path: &Path, metadata: &Metadata) -> u64 {
    if is_cloud_only(metadata) {
        return 0;
    }
    let path = wide(path);
    let mut high = 0;
    // SAFETY: `path` is null-terminated and outlives the call.
    unsafe {
        SetLastError(NO_ERROR);
        let low = GetCompressedFileSizeW(PCWSTR(path.as_ptr()), Some(&mut high));
        if low == INVALID_FILE_SIZE && GetLastError() != NO_ERROR {
            return metadata.len();
        }
        (u64::from(high) << 32) | u64::from(low)
    }
}

/// Identifies the file itself, whatever name it is reached by.
pub(crate) fn file_identity(path: &Path) -> io::Result<(u64, u128)> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).0)
        .open(path)?;
    let mut id = FILE_ID_INFO::default();
    // SAFETY: the buffer is a FILE_ID_INFO and its size is passed along.
    unsafe {
        GetFileInformationByHandleEx(
            handle(&file),
            FileIdInfo,
            (&raw mut id).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )?;
    }
    Ok((id.VolumeSerialNumber, u128::from_le_bytes(id.FileId.Identifier)))
}

pub(crate) fn free_space(folder: &Path) -> io::Result<u64> {
    let folder = wide(folder);
    let mut free = 0;
    // SAFETY: `folder` is null-terminated and outlives the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(folder.as_ptr()), Some(&mut free), None, None)? };
    Ok(free)
}

/// A file that is open, that no other program has open, and that is proven to
/// be the one that was checked.
pub(crate) struct Claimed {
    file: File,
}

impl Claimed {
    pub(crate) fn new(checked: &CheckedFile) -> Result<Self, SkipReason> {
        let file = OpenOptions::new()
            .access_mode(GENERIC_READ.0 | DELETE.0)
            // Sharing nothing means this fails if any program is using the file.
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(checked.path())?;
        let metadata = file.metadata()?;
        if is_link(&metadata) || final_path(&file)? != checked.path() {
            return Err(SkipReason::Link);
        }
        if !metadata.is_file() || Fingerprint::of(&metadata)? != checked.fingerprint() {
            return Err(SkipReason::Changed);
        }
        Ok(Self { file })
    }

    pub(crate) fn file(&mut self) -> &mut File {
        &mut self.file
    }

    /// Fails with `CrossesDevices` if `to` is on another drive and with
    /// `AlreadyExists` rather than replacing a file.
    pub(crate) fn rename(&self, to: &Path) -> io::Result<()> {
        let name: Vec<u16> = to.as_os_str().encode_wide().collect();
        let name_bytes = size_of_val(name.as_slice());
        let bytes = offset_of!(FILE_RENAME_INFO, FileName) + name_bytes + size_of::<u16>();
        // u64 units give the buffer the alignment the structure needs.
        let mut buffer =
            vec![0u64; bytes.max(size_of::<FILE_RENAME_INFO>()).div_ceil(size_of::<u64>())];
        let info: *mut FILE_RENAME_INFO = buffer.as_mut_ptr().cast();
        // SAFETY: the buffer is aligned, zeroed and large enough for the fixed
        // part plus the name and its terminating null.
        unsafe {
            (*info).FileNameLength = name_bytes as u32;
            let target = (&raw mut (*info).FileName).cast::<u16>();
            target.copy_from_nonoverlapping(name.as_ptr(), name.len());
        }
        self.set(FileRenameInfo, buffer.as_ptr().cast(), size_of_val(buffer.as_slice()))
    }

    pub(crate) fn delete(self) -> io::Result<()> {
        let info = FILE_DISPOSITION_INFO_EX {
            Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
                FILE_DISPOSITION_FLAG_DELETE.0
                    | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
                    | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
            ),
        };
        self.set(FileDispositionInfoEx, (&raw const info).cast(), size_of_val(&info))
    }

    fn set(
        &self,
        class: FILE_INFO_BY_HANDLE_CLASS,
        info: *const core::ffi::c_void,
        bytes: usize,
    ) -> io::Result<()> {
        // SAFETY: both callers pass a live buffer of the type `class` names,
        // together with its size.
        unsafe { SetFileInformationByHandle(handle(&self.file), class, info, bytes as u32) }
            .map_err(io_error)
    }
}

fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0u16; 512];
    loop {
        // SAFETY: the buffer's length is passed with it.
        let length = unsafe {
            GetFinalPathNameByHandleW(
                handle(file),
                &mut buffer,
                GETFINALPATHNAMEBYHANDLE_FLAGS::default(),
            )
        } as usize;
        match length {
            0 => return Err(io::Error::last_os_error()),
            // Too small: `length` is the size that would have been enough.
            _ if length >= buffer.len() => buffer.resize(length + 1, 0),
            _ => return Ok(OsString::from_wide(&buffer[..length]).into()),
        }
    }
}

/// How many items the recycle bin holds, on all drives, and their size.
pub(crate) fn recycle_bin_size() -> io::Result<(u64, u64)> {
    let mut info =
        SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: a null path means every drive; `info` states its own size.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.map_err(io_error)?;
    Ok((info.i64NumItems as u64, info.i64Size as u64))
}

pub(crate) fn empty_recycle_bin() -> io::Result<()> {
    // SAFETY: a null path means every drive, and no window is needed.
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    }
    .map_err(io_error)
}

fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Keeps the Win32 code, so `ErrorKind` works.
fn io_error(error: windows::core::Error) -> io::Error {
    match WIN32_ERROR::from_error(&error) {
        Some(code) => io::Error::from_raw_os_error(code.0 as i32),
        None => io::Error::other(error),
    }
}

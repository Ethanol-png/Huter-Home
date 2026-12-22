//! Folders that decide what the service trusts.
#![allow(unsafe_code)]

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::Security::Authorization::SE_FILE_OBJECT;
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, READ_CONTROL,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{GUID, HSTRING};

use hu_ipc::security::{Security, is_trusted};

/// Only the system and administrators, also for everything inside. Nothing is
/// taken over from the folder above.
const PRIVATE: &str = "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

/// Where the service keeps its files. Windows is asked for the place, because
/// anyone can change an environment variable.
pub fn data() -> io::Result<PathBuf> {
    Ok(known(&FOLDERID_ProgramData)?.join("Hueter Home"))
}

/// Whether only administrators can replace a program at this path.
pub fn is_in_program_files(program: &Path) -> io::Result<bool> {
    let programs = fs::canonicalize(known(&FOLDERID_ProgramFiles)?)?;
    Ok(fs::canonicalize(program)?.starts_with(programs))
}

fn known(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: Windows returns a string that belongs to us. It is copied and then
    // freed the way Windows asks for.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let copy = path.to_hstring();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(copy.to_os_string()))
    }
}

/// Makes a folder that only the system and administrators can open.
///
/// Every user may make folders in `ProgramData`, so one with this name could
/// already be there, prepared by someone else. Such a folder is moved out of
/// the way and never used.
pub fn make_private(folder: &Path) -> io::Result<()> {
    if fs::symlink_metadata(folder).is_ok() && !is_ours(folder)? {
        let mut aside = folder.as_os_str().to_owned();
        aside.push(format!(".not-ours-{}", std::process::id()));
        fs::rename(folder, aside)?;
    }
    let security = Security::parse(PRIVATE)?;
    let attributes = security.attributes();
    // SAFETY: the path and the attributes outlive the call.
    let made = unsafe { CreateDirectoryW(&HSTRING::from(folder), Some(&attributes)) };
    match made {
        Err(error) if error.code() != ERROR_ALREADY_EXISTS.to_hresult() => {
            Err(io::Error::other(error))
        }
        _ if is_ours(folder)? => Ok(()),
        _ => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    }
}

/// Whether it is a real folder that the system or the administrators own.
fn is_ours(folder: &Path) -> io::Result<bool> {
    let folder = open(folder)?;
    let metadata = folder.metadata()?;
    Ok(metadata.is_dir()
        && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
        && is_trusted(HANDLE(folder.as_raw_handle()), SE_FILE_OBJECT)?)
}

/// Opens the folder itself, not what it may link to.
fn open(folder: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0 | READ_CONTROL.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(folder)
}

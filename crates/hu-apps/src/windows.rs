//! The parts that only Windows can do.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::io::Write as _;
use std::os::windows::ffi::{OsStrExt as _, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop,
    FOLDERID_System, IShellLinkW, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC,
    SHELLEXECUTEINFOW, SHGetKnownFolderPath, SLGP_RAWPATH, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, Interface, PCWSTR};

use crate::installed::App;
use crate::leftovers::Shortcut;
use crate::uninstall::{StartError, command};

pub fn start_uninstaller(app: &App) -> Result<(), StartError> {
    let system = known_folder(&FOLDERID_System)
        .ok_or_else(|| StartError::Failed("its own folder can't be found".to_owned()))?;
    let expanded = App { uninstaller: app.uninstaller.as_deref().map(expand), ..app.clone() };
    let command = command(&expanded, &system).ok_or(StartError::NoUninstaller)?;
    if !command.program.is_file() {
        return Err(StartError::Missing(command.program.display().to_string()));
    }
    let program = HSTRING::from(command.program.as_path());
    let arguments = HSTRING::from(command.arguments.as_str());
    let folder = HSTRING::from(command.program.parent().unwrap_or(Path::new("")));
    on_a_shell_thread(move || {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpFile: PCWSTR(program.as_ptr()),
            lpParameters: PCWSTR(arguments.as_ptr()),
            lpDirectory: PCWSTR(folder.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: the structure says its own size, and the strings it points to
        // live until after the call. NOASYNC makes Windows finish with them
        // before it returns.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|error| {
            if error.code() == ERROR_CANCELLED.to_hresult() {
                StartError::Refused
            } else if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                .iter()
                .any(|missing| error.code() == missing.to_hresult())
            {
                StartError::Missing(program.to_string())
            } else {
                StartError::Failed(error.message())
            }
        })
    })
    .unwrap_or_else(|| Err(StartError::Failed("it didn't answer".to_owned())))
}

/// Runs `work` on a thread of its own, set up the way the shell's functions
/// ask for. `None` if that thread broke.
fn on_a_shell_thread<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                // SAFETY: the thread is new, so nothing else chose a mode for it,
                // and it ends right after the matching `CoUninitialize`.
                let ready = unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
                };
                let result = work();
                if ready.is_ok() {
                    // SAFETY: matches the successful call above.
                    unsafe { CoUninitialize() };
                }
                result
            })
            .join()
            .ok()
    })
}

/// Fills in `%ProgramFiles%` and the like.
fn expand(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let source = HSTRING::from(text);
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: `source` ends with a zero, and the buffer's length is passed on.
    let length = unsafe { ExpandEnvironmentStringsW(&source, Some(&mut buffer)) } as usize;
    match length {
        1..=32_768 => String::from_utf16_lossy(&buffer[..length - 1]),
        _ => text.to_owned(),
    }
}

/// The company named in a program file's version information.
pub fn company(program: &Path) -> Option<String> {
    let program = HSTRING::from(program);
    // SAFETY: the name ends with a zero. The call only reads.
    let size = unsafe { GetFileVersionInfoSizeW(&program, None) };
    if size == 0 {
        return None;
    }
    // Whole words, so that what Windows points into is aligned.
    let mut block = vec![0u32; (size as usize).div_ceil(4)];
    // SAFETY: the block holds at least the `size` bytes that are passed on.
    unsafe { GetFileVersionInfoW(&program, None, size, block.as_mut_ptr().cast()) }.ok()?;

    let find = |what: &str| -> Option<(*const u16, usize)> {
        let what = HSTRING::from(what);
        let mut value = std::ptr::null_mut();
        let mut length = 0;
        // SAFETY: the block was filled by the call above, and the name ends
        // with a zero. The answer points into the block.
        let found =
            unsafe { VerQueryValueW(block.as_ptr().cast(), &what, &mut value, &mut length) };
        (found.as_bool() && !value.is_null() && length > 0)
            .then_some((value.cast_const().cast(), length as usize))
    };
    // The language and code page of the texts; English and Unicode if unsaid.
    let language = match find(r"\VarFileInfo\Translation") {
        // SAFETY: a translation is two 16-bit numbers, and `length` counts bytes.
        Some((value, length)) if length >= 4 => unsafe {
            format!("{:04x}{:04x}", *value, *value.add(1))
        },
        _ => "040904b0".to_owned(),
    };
    let (value, length) = find(&format!(r"\StringFileInfo\{language}\CompanyName"))?;
    // SAFETY: for a text, `length` counts its 16-bit units, all inside the block.
    let text = unsafe { std::slice::from_raw_parts(value, length) };
    let text = String::from_utf16_lossy(text);
    let text = text.trim_end_matches('\0').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows returns a null-terminated string that we copy and then
    // free exactly once, as the documentation asks.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.0.cast()));
        path.is_absolute().then_some(path)
    }
}

/// The user's own shortcuts. One that can't be read is left out.
pub fn shortcuts() -> Vec<Shortcut> {
    shortcuts_in(&[&FOLDERID_Programs, &FOLDERID_Desktop])
}

/// What this user's shortcuts and everyone's open, Startup folders included.
pub fn every_shortcut_target() -> Vec<PathBuf> {
    let folders =
        [&FOLDERID_Programs, &FOLDERID_Desktop, &FOLDERID_CommonPrograms, &FOLDERID_PublicDesktop];
    shortcuts_in(&folders).into_iter().map(|shortcut| shortcut.opens).collect()
}

fn shortcuts_in(folders: &[&GUID]) -> Vec<Shortcut> {
    let mut paths = Vec::new();
    for folder in folders.iter().filter_map(|folder| known_folder(folder)) {
        collect_shortcuts(&folder, 0, &mut paths);
    }
    on_a_shell_thread(move || {
        paths
            .into_iter()
            .filter_map(|path| Some(Shortcut { opens: target(&path).ok()??, path }))
            .collect()
    })
    .unwrap_or_default()
}

/// Every scheduled task this user can see, as the text Windows' own tool
/// prints. `None` if it couldn't be asked.
pub fn scheduled_tasks() -> Option<String> {
    let tool = known_folder(&FOLDERID_System)?.join("schtasks.exe");
    let output = Command::new(tool)
        .args(["/query", "/xml", "ONE"])
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let bytes = output.stdout;
    Some(match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(wide) => {
            let units: Vec<u16> =
                wide.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
            String::from_utf16_lossy(&units)
        }
        None => String::from_utf8_lossy(&bytes).into_owned(),
    })
}

fn collect_shortcuts(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth < 4 {
            collect_shortcuts(&path, depth + 1, found);
        } else if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("lnk")) {
            found.push(path);
        }
    }
}

/// What a shortcut opens, as written in it. Windows isn't asked to search for a
/// target that has moved.
fn target(shortcut: &Path) -> windows::core::Result<Option<PathBuf>> {
    let mut buffer = [0u16; 1024];
    // SAFETY: runs on a thread that has set up COM. The strings and the buffer
    // outlive the calls.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(shortcut), STGM_READ)?;
        link.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
    }
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    let path = PathBuf::from(expand(&String::from_utf16_lossy(&buffer[..length])));
    Ok(path.is_absolute().then_some(path))
}

pub mod keys {
    //! Registry keys below `HKEY_CURRENT_USER`.

    use std::fmt::Write;

    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_registry::{CURRENT_USER, Key, Type};

    use crate::keys::{KeyError, Tree};

    fn failure(error: windows::core::Error) -> KeyError {
        if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() {
            KeyError::Gone
        } else {
            KeyError::Failed(error.message())
        }
    }

    pub fn read(path: &str) -> Result<Tree, KeyError> {
        read_key(&CURRENT_USER.open(path).map_err(failure)?, 0)
    }

    fn read_key(key: &Key, depth: u32) -> Result<Tree, KeyError> {
        if depth > 64 {
            return Err(KeyError::TooBig);
        }
        let mut tree = Tree::default();
        for (name, value) in key.values().map_err(failure)? {
            let mut data = String::with_capacity(value.len() * 2);
            for byte in value.iter() {
                let _ = write!(data, "{byte:02x}");
            }
            tree.values.push((name, value.ty().into(), data));
        }
        tree.values.sort();
        for name in key.keys().map_err(failure)? {
            let below = key.open(&name).map_err(failure)?;
            tree.keys.insert(name, read_key(&below, depth + 1)?);
        }
        Ok(tree)
    }

    pub fn remove(path: &str) -> Result<(), KeyError> {
        CURRENT_USER.remove_tree(path).map_err(failure)
    }

    pub fn write(path: &str, tree: &Tree) -> Result<(), KeyError> {
        write_key(&CURRENT_USER.create(path).map_err(failure)?, tree)
    }

    fn write_key(key: &Key, tree: &Tree) -> Result<(), KeyError> {
        for (name, kind, data) in &tree.values {
            let bytes = bytes(data).ok_or_else(|| KeyError::Failed("damaged copy".to_owned()))?;
            key.set_bytes(name, Type::from(*kind), &bytes).map_err(failure)?;
        }
        for (name, below) in &tree.keys {
            write_key(&key.create(name).map_err(failure)?, below)?;
        }
        Ok(())
    }

    fn bytes(hexadecimal: &str) -> Option<Vec<u8>> {
        let digit = |byte: u8| char::from(byte).to_digit(16);
        let (pairs, rest) = hexadecimal.as_bytes().as_chunks::<2>();
        if !rest.is_empty() {
            return None;
        }
        pairs.iter().map(|[a, b]| u8::try_from(digit(*a)? * 16 + digit(*b)?).ok()).collect()
    }
}

/// Who signed each file, empty where nobody did. The paths go to PowerShell as
/// numbers on its input, so that no name is ever read as a command.
pub fn signers(files: &[PathBuf]) -> Option<Vec<String>> {
    const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
        [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
        $input | ForEach-Object { $path = -join [char[]][int[]]($_ -split ','); \
        '=' + (Get-AuthenticodeSignature -LiteralPath $path).SignerCertificate.Subject }";
    let tool = known_folder(&FOLDERID_System)?.join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(tool)
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        // One that PowerShell 7 left behind would hide Windows' own modules.
        .env_remove("PSModulePath")
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut lines = String::new();
    for file in files {
        let units: Vec<String> =
            file.as_os_str().encode_wide().map(|unit| unit.to_string()).collect();
        lines.push_str(&units.join(","));
        lines.push('\n');
    }
    let mut input = child.stdin.take()?;
    // On its own thread: the answers fill up while the questions go in.
    let writer = std::thread::spawn(move || input.write_all(lines.as_bytes()));
    let output = child.wait_with_output().ok()?;
    writer.join().ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let signers: Vec<String> = text
        .lines()
        .filter_map(|line| line.trim_start_matches('\u{feff}').strip_prefix('='))
        .map(str::to_owned)
        .collect();
    (signers.len() == files.len()).then_some(signers)
}

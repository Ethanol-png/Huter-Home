//! Opening a file in Windows Sandbox: a second, throwaway Windows.
//!
//! The person picks one file. Hüter copies it into a folder of its own, which is
//! all the sandbox gets to see, and only to read. Nothing runs in the sandbox by
//! itself. The screen never names a path.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use hu_cleaner::Locations;
use serde::Serialize;
use tauri::{Runtime, State};

use super::drive::dialog;
use crate::answer::{Answer, Problem, work};
use crate::folders::{self, ONLY_ON_WINDOWS};

/// The file the person picked in Windows' own dialog.
#[derive(Default)]
pub struct SandboxPicked(Mutex<Option<PathBuf>>);

impl SandboxPicked {
    fn get(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "sandbox/"))]
pub struct SandboxState {
    /// Whether this PC has the program.
    pub installed: bool,
    /// The file picked earlier, to show.
    pub picked: Option<String>,
}

/// Only one of copying and tidying at a time.
static TURN: Mutex<()> = Mutex::new(());

/// The folder in Hüter's own data where the copies go. The uninstaller removes
/// it too.
const FOLDER: &str = "sandbox";
/// What the sandbox shows on its desktop.
const SHARED: &str = "from-your-pc";

const MISSING: &str = "Windows Sandbox isn't on this PC. Your edition of Windows may not have it \
    (Home doesn't), or it is an optional feature that is switched off. On Pro, Enterprise or \
    Education you can switch it on yourself: search for “Turn Windows features on or off”, tick \
    Windows Sandbox and restart. Hüter doesn't change that.";

#[tauri::command]
pub async fn sandbox_state(picked: State<'_, SandboxPicked>) -> Answer<SandboxState> {
    let picked = picked.get().map(|path| path.display().to_string());
    work(move || {
        let windows = Locations::of_this_pc().windows.ok_or_else(only_on_windows)?;
        Ok(SandboxState { installed: program(&windows).is_file(), picked })
    })
    .await
}

/// Lets the person pick the file. Nothing is copied yet. `None` if they closed
/// the dialog.
#[tauri::command]
pub async fn sandbox_pick<R: Runtime>(
    window: tauri::Window<R>,
    picked: State<'_, SandboxPicked>,
) -> Answer<Option<String>> {
    let choice =
        dialog(&window).set_title("Pick the file to open in the sandbox").pick_file().await;
    Ok(choice.map(|choice| {
        let path = choice.path().to_path_buf();
        let name = path.display().to_string();
        *picked.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
        name
    }))
}

/// Copies the picked file and opens a sandbox that sees only the copy.
#[tauri::command]
pub async fn sandbox_open(picked: State<'_, SandboxPicked>) -> Answer<()> {
    let source =
        picked.get().ok_or_else(|| Problem::new("nothing-picked", "Pick a file first."))?;
    work(move || {
        let windows = Locations::of_this_pc().windows.ok_or_else(only_on_windows)?;
        let root = own_folder().ok_or_else(only_on_windows)?;
        open_in(&windows, &root, &source, |program, setup| {
            std::process::Command::new(program).arg(setup).spawn().map(drop)
        })
    })
    .await
}

/// Deletes the copies of earlier times. For when the app starts.
pub fn forget_old() {
    if let Some(root) = own_folder() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        clean(&root);
    }
}

fn own_folder() -> Option<PathBuf> {
    Some(folders::data()?.join(FOLDER))
}

fn only_on_windows() -> Problem {
    Problem::new("only-on-windows", ONLY_ON_WINDOWS)
}

/// Always by its full path, so that no other program of the same name is run.
fn program(windows: &Path) -> PathBuf {
    windows.join("System32").join("WindowsSandbox.exe")
}

fn open_in(
    windows: &Path,
    root: &Path,
    source: &Path,
    launch: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Answer<()> {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    clean(root);
    let program = program(windows);
    if !program.is_file() {
        return Err(Problem::new("missing", MISSING));
    }
    let name = source
        .file_name()
        .filter(|_| source.is_file())
        .ok_or_else(|| Problem::new("gone", "That file isn't there any more. Pick it again."))?;
    fs::create_dir_all(root).map_err(|error| failed(&error))?;
    let nanos = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
    let folder = root.join(format!("{nanos:x}"));
    fs::create_dir(&folder).map_err(|error| failed(&error))?;
    let opened = prepare(&folder, source, &folder.join(SHARED).join(name)).and_then(|setup| {
        launch(&program, &setup).map_err(|error| {
            Problem::new("not-started", format!("Windows didn't start the sandbox: {error}."))
        })
    });
    if opened.is_err() {
        let _ = fs::remove_dir_all(&folder);
    }
    opened
}

/// Copies the file and writes the sandbox's setup beside the shared folder,
/// where the sandbox can't see it.
fn prepare(folder: &Path, source: &Path, copy: &Path) -> Answer<PathBuf> {
    let shared = folder.join(SHARED);
    fs::create_dir(&shared).map_err(|error| failed(&error))?;
    let text = shared.to_str().ok_or_else(|| {
        Problem::new("bad-path", "Windows can't describe Hüter's folder to the sandbox.")
    })?;
    fs::copy(source, copy).map_err(|error| failed(&error))?;
    // An antivirus may take the copy away as soon as it is written.
    if !copy.is_file() {
        return Err(blocked());
    }
    keep_mark(source, copy).map_err(|error| {
        Problem::new(
            "mark",
            format!("Hüter couldn't mark the copy as downloaded, so it stopped: {error}."),
        )
    })?;
    let setup = folder.join("open.wsb");
    fs::write(&setup, configuration(text)).map_err(|error| failed(&error))?;
    Ok(setup)
}

fn blocked() -> Problem {
    Problem::new(
        "blocked",
        "Microsoft Defender or another antivirus blocked the copy, so Hüter stopped. Don't open \
         this file. Windows Security says what it found.",
    )
}

fn failed(error: &io::Error) -> Problem {
    // Windows' own numbers for "this is a virus" and "the virus was deleted".
    if cfg!(windows) && matches!(error.raw_os_error(), Some(225 | 226)) {
        return blocked();
    }
    Problem::new("copy", format!("Hüter couldn't copy the file: {error}."))
}

/// Windows notes on a downloaded file that it came from the internet. The copy
/// keeps that note. A read-only copy couldn't be tidied away, so that goes.
#[cfg(windows)]
fn keep_mark(from: &Path, to: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(to)?.permissions();
    if permissions.readonly() {
        // On Windows this is one attribute, and lets nobody else in.
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(to, permissions)?;
    }
    let mark = |path: &Path| {
        let mut name = path.as_os_str().to_owned();
        name.push(":Zone.Identifier");
        PathBuf::from(name)
    };
    // No note to read, as on most files and on drives that can't hold one.
    let Ok(note) = fs::read(mark(from)) else { return Ok(()) };
    if fs::read(mark(to)).ok().as_ref() != Some(&note) {
        fs::write(mark(to), note)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn keep_mark(_: &Path, _: &Path) -> io::Result<()> {
    Ok(())
}

/// The sandbox's setup: one folder, only to read; nothing that leads out; and no
/// command that runs when it starts.
fn configuration(shared: &str) -> String {
    let shared = shared
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;");
    format!(
        "<Configuration>
  <VGpu>Disable</VGpu>
  <Networking>Disable</Networking>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>{shared}</HostFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <ProtectedClient>Enable</ProtectedClient>
  <PrinterRedirection>Disable</PrinterRedirection>
  <ClipboardRedirection>Disable</ClipboardRedirection>
</Configuration>
"
    )
}

/// Empties Hüter's folder of copies. Links are removed and never followed, and
/// what is in use stays until next time.
fn clean(root: &Path) {
    // If the folder itself were a link, its contents wouldn't be Hüter's.
    if !fs::symlink_metadata(root).is_ok_and(|meta| meta.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let _ = match entry.file_type() {
            Ok(kind) if kind.is_dir() => fs::remove_dir_all(&path),
            // A link to a folder needs the second on Windows.
            _ => fs::remove_file(&path).or_else(|_| fs::remove_dir(&path)),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up Windows folder with the program in it, a picked file and
    /// Hüter's folder of copies.
    fn pc() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let windows = temp.path().join("Windows");
        fs::create_dir_all(windows.join("System32")).unwrap();
        fs::write(program(&windows), "").unwrap();
        let source = temp.path().join("Downloads").join("Tom's & co.pdf");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "harmless").unwrap();
        let root = temp.path().join("data").join(FOLDER);
        (temp, windows, root, source)
    }

    fn only_folder(root: &Path) -> PathBuf {
        let folders: Vec<_> = fs::read_dir(root).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(folders.len(), 1, "{folders:?}");
        folders[0].clone()
    }

    #[test]
    fn the_setup_is_exactly_this() {
        assert_eq!(
            configuration(r"C:\Users\sam\AppData\Local\x\sandbox\1\from-your-pc"),
            r"<Configuration>
  <VGpu>Disable</VGpu>
  <Networking>Disable</Networking>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>C:\Users\sam\AppData\Local\x\sandbox\1\from-your-pc</HostFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <ProtectedClient>Enable</ProtectedClient>
  <PrinterRedirection>Disable</PrinterRedirection>
  <ClipboardRedirection>Disable</ClipboardRedirection>
</Configuration>
"
        );
    }

    #[test]
    fn a_path_cannot_add_to_the_setup() {
        let hostile = r#"C:\a</HostFolder></MappedFolder></MappedFolders><LogonCommand>"&'"#;
        let setup = configuration(hostile);
        assert!(!setup.contains("<LogonCommand>"), "{setup}");
        assert_eq!(setup.matches("</HostFolder>").count(), 1);
        assert!(setup.contains(
            "C:\\a&lt;/HostFolder&gt;&lt;/MappedFolder&gt;&lt;/MappedFolders&gt;\
             &lt;LogonCommand&gt;&quot;&amp;&apos;"
        ));
    }

    #[test]
    fn the_sandbox_is_given_a_copy_and_never_the_original_folder() {
        let (temp, windows, root, source) = pc();
        let mut ran = None;
        open_in(&windows, &root, &source, |program, setup| {
            ran = Some((program.to_owned(), setup.to_owned()));
            Ok(())
        })
        .unwrap();
        let (started, setup) = ran.unwrap();
        assert_eq!(started, program(&windows));
        let folder = only_folder(&root);
        assert_eq!(setup, folder.join("open.wsb"));
        let shared = folder.join(SHARED);
        assert_eq!(fs::read(shared.join("Tom's & co.pdf")).unwrap(), b"harmless");
        assert_eq!(fs::read_dir(&shared).unwrap().count(), 1);
        let setup = fs::read_to_string(setup).unwrap();
        assert_eq!(setup, configuration(shared.to_str().unwrap()));
        assert!(!setup.contains(temp.path().join("Downloads").to_str().unwrap()));
        assert!(source.is_file());
    }

    #[test]
    fn a_missing_program_is_said_and_nothing_is_copied() {
        let (temp, _, root, source) = pc();
        let without = temp.path().join("OtherWindows");
        let problem = open_in(&without, &root, &source, |_, _| panic!("started")).unwrap_err();
        assert_eq!(problem.code, "missing");
        assert!(problem.text.contains("edition") && problem.text.contains("switch it on"));
        assert!(!root.exists());
    }

    #[test]
    fn a_sandbox_that_does_not_start_leaves_no_copy() {
        let (_temp, windows, root, source) = pc();
        let refuse = |_: &Path, _: &Path| Err(io::Error::other("no"));
        assert_eq!(open_in(&windows, &root, &source, refuse).unwrap_err().code, "not-started");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        let gone = source.with_file_name("gone.pdf");
        assert_eq!(open_in(&windows, &root, &gone, |_, _| Ok(())).unwrap_err().code, "gone");
    }

    #[test]
    fn old_copies_go_and_nothing_outside_hueters_folder_does() {
        let (temp, windows, root, source) = pc();
        open_in(&windows, &root, &source, |_, _| Ok(())).unwrap();
        let first = only_folder(&root);
        let beside = temp.path().join("data").join("quarantine");
        fs::create_dir_all(&beside).unwrap();
        fs::write(beside.join("kept"), "").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(source.parent().unwrap(), root.join("link")).unwrap();
        open_in(&windows, &root, &source, |_, _| Ok(())).unwrap();
        assert!(!first.exists());
        only_folder(&root);
        clean(&root);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        assert!(source.is_file() && beside.join("kept").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_of_copies_that_is_a_link_is_left_alone() {
        let (temp, _, root, source) = pc();
        fs::create_dir_all(temp.path().join("data")).unwrap();
        std::os::unix::fs::symlink(source.parent().unwrap(), &root).unwrap();
        clean(&root);
        assert!(source.is_file());
    }

    #[test]
    fn the_uninstaller_removes_the_folder_of_copies() {
        let hooks = include_str!("../../windows/hooks.nsh");
        assert!(hooks.contains(&format!(r#"rd /s /q "$LOCALAPPDATA\${{BUNDLEID}}\{FOLDER}""#)));
    }
}

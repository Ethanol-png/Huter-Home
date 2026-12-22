//! Starting an app's own uninstaller, the way Windows' settings do.
//!
//! The command comes from the registry entry the app made for itself. Nobody
//! else gets a say: the screen names an app by its id, and never a command. If
//! the uninstaller needs an administrator, Windows asks the person.

use std::path::{Path, PathBuf};

use crate::installed::App;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    /// As written, because every uninstaller reads them its own way.
    pub arguments: String,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StartError {
    #[error("this app came without an uninstaller")]
    NoUninstaller,
    #[error("its uninstaller is missing: {0}")]
    Missing(String),
    #[error("you answered no when Windows asked for permission")]
    Refused,
    #[error("this only works on Windows")]
    Unsupported,
    #[error("Windows couldn't start its uninstaller: {0}")]
    Failed(String),
}

/// Works out what to run. `system` is Windows' own program folder.
pub fn command(app: &App, system: &Path) -> Option<Command> {
    if let Some(code) = &app.product_code {
        return Some(Command {
            program: system.join("msiexec.exe"),
            arguments: format!("/x {code}"),
        });
    }
    let (program, arguments) = split(app.uninstaller.as_deref()?.trim())?;
    let is_msi = file_name(program).eq_ignore_ascii_case("msiexec.exe")
        || program.eq_ignore_ascii_case("msiexec");
    if is_msi {
        // Many entries say /I, which opens a "repair or remove" window.
        let code = arguments.split(['{', '}']).nth(1)?;
        let code = format!("{{{code}}}");
        return crate::installed::is_product_code(&code).then(|| Command {
            program: system.join("msiexec.exe"),
            arguments: format!("/x {code}"),
        });
    }
    // A bare name would run whatever is found first under that name.
    let program = match program.contains(['\\', '/']) {
        true => PathBuf::from(program),
        false => system.join(program),
    };
    Some(Command { program, arguments: arguments.to_owned() })
}

/// Splits a command line after its program. Without quotes the path may hold
/// spaces, so it ends after the first `.exe`.
fn split(line: &str) -> Option<(&str, &str)> {
    let (program, arguments) = match line.strip_prefix('"') {
        Some(rest) => rest.split_once('"')?,
        None => {
            let lower = line.to_ascii_lowercase();
            let end = lower
                .match_indices(".exe")
                .map(|(at, found)| at + found.len())
                .find(|end| lower[*end..].chars().next().is_none_or(char::is_whitespace));
            line.split_at(end.unwrap_or_else(|| line.find(' ').unwrap_or(line.len())))
        }
    };
    (!program.is_empty()).then(|| (program, arguments.trim()))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Starts the uninstaller and returns. Most of them start a second program and
/// close the first, so waiting for one to end would say nothing.
#[cfg(windows)]
pub fn start(app: &App) -> Result<(), StartError> {
    if !app.can_uninstall {
        return Err(StartError::NoUninstaller);
    }
    crate::windows::start_uninstaller(app)
}

#[cfg(not(windows))]
pub fn start(_: &App) -> Result<(), StartError> {
    Err(StartError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0}";

    fn run(uninstaller: &str) -> Option<(String, String)> {
        let app = App {
            id: String::new(),
            name: "App".to_owned(),
            version: None,
            publisher: None,
            bytes: None,
            installed_on: None,
            for_everyone: false,
            can_uninstall: true,
            folder: None,
            uninstaller: Some(uninstaller.to_owned()),
            product_code: None,
        };
        let command = command(&app, Path::new("SYSTEM"))?;
        Some((command.program.to_string_lossy().replace('\\', "/"), command.arguments))
    }

    fn some(program: &str, arguments: &str) -> Option<(String, String)> {
        Some((program.to_owned(), arguments.to_owned()))
    }

    #[test]
    fn command_lines_are_split_after_the_program() {
        assert_eq!(
            run(r#""C:\Program Files\App\unins000.exe" /SILENT"#),
            some("C:/Program Files/App/unins000.exe", "/SILENT")
        );
        assert_eq!(
            run(r"C:\Program Files\App.exes\Uninstall.EXE _?=C:\Program Files"),
            some("C:/Program Files/App.exes/Uninstall.EXE", r"_?=C:\Program Files")
        );
        assert_eq!(run(r#""C:\App\unins.exe"#), None);
        assert_eq!(run("\"\""), None);
        assert_eq!(run(""), None);
    }

    #[test]
    fn windows_installer_always_removes() {
        let expected = some("SYSTEM/msiexec.exe", &format!("/x {CODE}"));
        assert_eq!(run(&format!("MsiExec.exe /I{CODE}")), expected);
        assert_eq!(run(&format!(r"C:\Windows\System32\msiexec.exe /X {CODE} REBOOT=no")), expected);
        assert_eq!(run("MsiExec.exe /i package.msi"), None);
    }

    #[test]
    fn a_bare_name_only_means_windows_own_program() {
        assert_eq!(run("rundll32.exe a.dll,b"), some("SYSTEM/rundll32.exe", "a.dll,b"));
    }
}

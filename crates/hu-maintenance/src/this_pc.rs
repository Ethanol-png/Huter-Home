use std::sync::Arc;

use crate::Maintenance;

/// The PC this program runs on. Everything is unsupported outside Windows.
pub fn this_pc() -> Arc<dyn Maintenance> {
    #[cfg(windows)]
    return Arc::new(windows_pc::ThisPc);
    #[cfg(not(windows))]
    Arc::new(NotWindows)
}

#[cfg(not(windows))]
struct NotWindows;

#[cfg(not(windows))]
impl Maintenance for NotWindows {
    fn newest_restore_point(&self) -> Result<Option<i64>, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn make_restore_point(&self) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn restart_pending(&self) -> Result<bool, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn clean_components(&self, _: hu_fix::Tell<'_>) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn clear_downloads(&self) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn check_files(&self) -> Result<crate::FileCheck, hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
    fn optimize_drives(&self) -> Result<(), hu_fix::Problem> {
        Err(hu_fix::Problem::Unsupported)
    }
}

#[cfg(windows)]
mod windows_pc {
    use std::collections::HashMap;
    use std::io::Read as _;
    use std::os::windows::process::CommandExt as _;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use hu_fix::{Problem, Tell};
    use time::OffsetDateTime;
    use windows_registry::LOCAL_MACHINE;
    use wmi::{Variant, WMIConnection, WMIError};

    use crate::{FileCheck, Maintenance, RECENT_SECONDS, read};

    pub(super) struct ThisPc;

    const NO_WINDOW: u32 = 0x0800_0000;
    const RESTART_NEEDED: i32 = 3010;
    const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;
    /// What WMI says of a class that this edition of Windows doesn't have.
    const INVALID_CLASS: i32 = 0x8004_1010_u32 as i32;

    fn problem(error: WMIError) -> Problem {
        Problem::failed(error)
    }

    /// With System Protection off, the call to make a restore point can fail
    /// outright rather than answer.
    fn not_made(error: WMIError) -> Problem {
        let code = match error {
            WMIError::HResultError { hres } => hres.cast_unsigned(),
            _ => 0,
        };
        Problem::failed(read::no_restore_point(code))
    }

    fn connect() -> Result<WMIConnection, Problem> {
        WMIConnection::with_namespace_path(r"ROOT\DEFAULT").map_err(problem)
    }

    fn windows_folder() -> Result<PathBuf, Problem> {
        std::env::var_os("SystemRoot").map(PathBuf::from).ok_or(Problem::Unsupported)
    }

    /// Runs one of Windows' own programs, by its full path so that no other of
    /// that name can take its place, and gives back what it printed. `tell`
    /// hears how far it is.
    fn output(program: &str, arguments: &[&str], tell: Tell<'_>) -> Result<String, Problem> {
        let mut child = Command::new(windows_folder()?.join(program))
            .args(arguments)
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Problem::failed)?;
        let mut text = String::new();
        if let Some(mut output) = child.stdout.take() {
            let mut part = [0; 512];
            loop {
                let length = output.read(&mut part).map_err(Problem::failed)?;
                if length == 0 {
                    break;
                }
                text.push_str(&String::from_utf8_lossy(&part[..length]));
                tell(read::percent(&text));
            }
        }
        let status = child.wait().map_err(Problem::failed)?;
        match status.code() {
            Some(0 | RESTART_NEEDED) => Ok(text),
            code => {
                let reason = text.lines().rev().find(|line| !line.trim().is_empty());
                Err(Problem::failed(format!(
                    "{} (code {})",
                    reason.unwrap_or("Windows gave no reason").trim(),
                    code.unwrap_or_default()
                )))
            }
        }
    }

    fn run(program: &str, arguments: &[&str], tell: Tell<'_>) -> Result<(), Problem> {
        output(program, arguments, tell).map(drop)
    }

    fn powershell(command: &str) -> Result<String, Problem> {
        output(
            r"System32\WindowsPowerShell\v1.0\powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", command],
            &|_| (),
        )
    }

    /// Has DISM look at, or repair, the store Windows repairs itself from.
    /// PowerShell names what it found in the same words in every language.
    fn image(switch: &str) -> Result<read::Store, Problem> {
        let command = format!(
            "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
             try {{ (Repair-WindowsImage -Online {switch}).ImageHealthState.ToString() }} \
             catch {{ $_.Exception.Message; exit 1 }}"
        );
        read::store(&powershell(&command)?)
            .ok_or_else(|| Problem::failed("Windows didn't say how its stored files are"))
    }

    /// Runs System File Checker, and reads what it did from Windows' log: what
    /// it prints is in the PC's language.
    fn system_files() -> Result<FileCheck, Problem> {
        let windows = windows_folder()?;
        let mark = read::Mark::new(windows.join(r"Logs\CBS\CBS.log")).map_err(Problem::failed)?;
        let status = Command::new(windows.join(r"System32\sfc.exe"))
            .arg("/scannow")
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(Problem::failed)?;
        // The log is written by another of Windows' programs.
        std::thread::sleep(Duration::from_secs(2));
        let log = mark.since().map_err(Problem::failed)?;
        let found = log.map_or(FileCheck::Unknown, |log| read::system_files(&log));
        // A run that didn't finish says nothing of the files it didn't reach.
        Ok(if status.success() || found == FileCheck::Damaged { found } else { FileCheck::Unknown })
    }

    impl ThisPc {
        /// Windows can answer yes and list the point a little later, or keep
        /// none at all, as with no room set aside for restore points. So it
        /// only counts once it is listed.
        fn wait_to_be_listed(&self) -> Result<(), Problem> {
            for _ in 0..12 {
                let newest = self.newest_restore_point()?;
                let now = OffsetDateTime::now_utc().unix_timestamp();
                if newest.is_some_and(|made| now - made < RECENT_SECONDS) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_secs(5));
            }
            Err(Problem::failed(
                "Windows said it made a restore point, but none is listed. Check that System Protection is on for the Windows drive.",
            ))
        }
    }

    impl Maintenance for ThisPc {
        fn newest_restore_point(&self) -> Result<Option<i64>, Problem> {
            let points: Vec<HashMap<String, Variant>> = connect()?
                .raw_query("SELECT CreationTime FROM SystemRestore")
                .map_err(|error| match error {
                    WMIError::HResultError { hres: INVALID_CLASS } => Problem::Unsupported,
                    error => problem(error),
                })?;
            let mut newest = None;
            for point in points {
                let Some(Variant::String(text)) = point.get("CreationTime") else {
                    return Err(Problem::failed("Windows gave a restore point without a time"));
                };
                let made = read::wmi_time(text)
                    .ok_or_else(|| Problem::failed("Windows gave a time that can't be read"))?;
                newest = newest.max(Some(made));
            }
            Ok(newest)
        }

        fn make_restore_point(&self) -> Result<(), Problem> {
            const CLASS: &str = "SystemRestore";
            const METHOD: &str = "CreateRestorePoint";
            let wmi = connect()?;
            let signature = wmi
                .get_object(CLASS)
                .and_then(|class| class.get_method(METHOD))
                .map_err(not_made)?
                .ok_or(Problem::Unsupported)?;
            let input = signature.spawn_instance().map_err(not_made)?;
            let arguments = [
                ("Description", Variant::String("Hueter Home".to_owned())),
                // A change of settings, at its beginning.
                ("RestorePointType", Variant::UI4(12)),
                ("EventType", Variant::UI4(100)),
            ];
            for (name, value) in arguments {
                input.put_property(name, value).map_err(not_made)?;
            }
            let output = wmi.exec_method(CLASS, METHOD, Some(&input)).map_err(not_made)?;
            let result = output.and_then(|output| output.get_property("ReturnValue").ok());
            let code = match result {
                Some(Variant::UI4(code)) => code,
                Some(Variant::I4(code)) => code.cast_unsigned(),
                _ => return Err(Problem::failed("Windows didn't say whether it worked")),
            };
            match code {
                0 => self.wait_to_be_listed(),
                code => Err(Problem::failed(read::no_restore_point(code))),
            }
        }

        fn restart_pending(&self) -> Result<bool, Problem> {
            const MARKS: [&str; 2] = [
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
            ];
            for mark in MARKS {
                match LOCAL_MACHINE.open(mark) {
                    Ok(_) => return Ok(true),
                    Err(error) if error.code().0 == NOT_FOUND => {}
                    Err(error) => return Err(Problem::failed(error)),
                }
            }
            Ok(false)
        }

        fn clean_components(&self, tell: Tell<'_>) -> Result<(), Problem> {
            // Never /ResetBase: that would stop updates from being removed.
            let arguments =
                ["/Online", "/English", "/NoRestart", "/Cleanup-Image", "/StartComponentCleanup"];
            run(r"System32\Dism.exe", &arguments, tell)
        }

        fn clear_downloads(&self) -> Result<(), Problem> {
            powershell("$ErrorActionPreference = 'Stop'; Delete-DeliveryOptimizationCache -Force")
                .map(drop)
        }

        fn check_files(&self) -> Result<FileCheck, Problem> {
            let store = match image("-ScanHealth")? {
                read::Store::Healthy => FileCheck::Intact,
                // Only repairs what the scan found damaged. Without a good copy
                // to be had, it stays damaged.
                read::Store::Repairable => match image("-RestoreHealth") {
                    Ok(read::Store::Healthy) => FileCheck::Repaired,
                    _ => FileCheck::Damaged,
                },
                read::Store::NonRepairable => FileCheck::Damaged,
            };
            Ok(read::combined(store, system_files()?))
        }

        fn optimize_drives(&self) -> Result<(), Problem> {
            // All drives, each the way that suits it.
            run(r"System32\Defrag.exe", &["/C", "/O"], &|_| ())
        }
    }
}

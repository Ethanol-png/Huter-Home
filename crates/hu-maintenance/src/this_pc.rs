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

    use crate::{Maintenance, RECENT_SECONDS, read};

    pub(super) struct ThisPc;

    const NO_WINDOW: u32 = 0x0800_0000;
    const RESTART_NEEDED: i32 = 3010;
    /// Windows' answer when System Protection is off.
    const SERVICE_DISABLED: u32 = 1058;
    const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;
    /// What WMI says of a class that this edition of Windows doesn't have.
    const INVALID_CLASS: i32 = 0x8004_1010_u32 as i32;

    fn problem(error: WMIError) -> Problem {
        Problem::failed(error)
    }

    fn connect() -> Result<WMIConnection, Problem> {
        WMIConnection::with_namespace_path(r"ROOT\DEFAULT").map_err(problem)
    }

    /// Runs one of Windows' own programs, by its full path so that no other of
    /// that name can take its place. `tell` hears the output as it comes.
    fn run(program: &str, arguments: &[&str], tell: Tell<'_>) -> Result<(), Problem> {
        let windows = std::env::var_os("SystemRoot").ok_or(Problem::Unsupported)?;
        let mut child = Command::new(PathBuf::from(windows).join(program))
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
            Some(0 | RESTART_NEEDED) => Ok(()),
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
                "Windows said it made a restore point, but none is listed. Check that System Protection is on for the Windows drive",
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
                .map_err(problem)?
                .ok_or(Problem::Unsupported)?;
            let input = signature.spawn_instance().map_err(problem)?;
            let arguments = [
                ("Description", Variant::String("Hueter Home".to_owned())),
                // A change of settings, at its beginning.
                ("RestorePointType", Variant::UI4(12)),
                ("EventType", Variant::UI4(100)),
            ];
            for (name, value) in arguments {
                input.put_property(name, value).map_err(problem)?;
            }
            let output = wmi.exec_method(CLASS, METHOD, Some(&input)).map_err(problem)?;
            let result = output.and_then(|output| output.get_property("ReturnValue").ok());
            let code = match result {
                Some(Variant::UI4(code)) => code,
                Some(Variant::I4(code)) => code.cast_unsigned(),
                _ => return Err(Problem::failed("Windows didn't say whether it worked")),
            };
            match code {
                0 => self.wait_to_be_listed(),
                SERVICE_DISABLED => Err(Problem::failed(
                    "System Protection is off for the Windows drive. You can turn it on in Windows under \"Create a restore point\"",
                )),
                code => Err(Problem::failed(format!("Windows answered with code {code}"))),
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
            let command =
                "$ErrorActionPreference = 'Stop'; Delete-DeliveryOptimizationCache -Force";
            run(
                r"System32\WindowsPowerShell\v1.0\powershell.exe",
                &["-NoProfile", "-NonInteractive", "-Command", command],
                &|_| (),
            )
        }

        fn optimize_drives(&self) -> Result<(), Problem> {
            // All drives, each the way that suits it.
            run(r"System32\Defrag.exe", &["/C", "/O"], &|_| ())
        }
    }
}

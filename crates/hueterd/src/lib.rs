//! The Hüter service, `hueterd`.
//!
//! It runs as the system and does what the app can't do without administrator
//! rights: the actions in [`actions`], and nothing else. `hu-ipc` decides who may
//! ask, and `hu-fix` keeps the way back.
//!
//! The program is `apps/desktop/src/bin/hueterd.rs`, so that the installer puts it
//! next to the app. It has four commands:
//!
//! - `hueterd run` is what Windows starts.
//! - `hueterd install` and `hueterd uninstall` are for the installer.
//! - `hueterd approve <ticket>` runs behind Windows' prompt.

mod actions;
#[cfg(windows)]
mod windows;

use std::process::ExitCode;

pub use actions::actions;

/// Runs the program with its command-line arguments.
pub fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hueterd: {error}");
            ExitCode::FAILURE
        }
    }
}

type Outcome = Result<(), Box<dyn std::error::Error>>;

#[cfg(windows)]
fn run(arguments: &[&str]) -> Outcome {
    match arguments {
        ["run"] => windows::run(),
        ["install"] => windows::install(),
        ["uninstall"] => windows::uninstall(),
        ["approve", ticket] => windows::approve(ticket),
        _ => Err("use run, install, uninstall or approve".into()),
    }
}

#[cfg(not(windows))]
fn run(_: &[&str]) -> Outcome {
    Err("the service only works on Windows so far".into())
}

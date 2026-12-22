//! The service's program. It is part of the app's package so that the installer
//! puts it next to the app. Everything it does is in `crates/hueterd`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    hueterd::main()
}

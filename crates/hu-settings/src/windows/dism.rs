//! Windows' own tool for its optional parts.

use std::io::Read as _;
use std::os::windows::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use hu_fix::{Problem, Tell};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use super::answers::{feature, percent};
use crate::Feature;

const RESTART_NEEDED: i32 = 3010;

/// Runs DISM and returns what it wrote, always in English.
fn dism(arguments: &[&str], tell: Tell<'_>) -> Result<String, Problem> {
    // The full path, so that no other program of that name can take its place.
    let windows = std::env::var_os("SystemRoot").ok_or(Problem::Unsupported)?;
    let program = PathBuf::from(windows).join(r"System32\Dism.exe");
    let mut dism = Command::new(program)
        .args(["/Online", "/English", "/NoRestart"])
        .args(arguments)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(Problem::failed)?;
    let mut text = String::new();
    if let Some(mut output) = dism.stdout.take() {
        let mut part = [0; 512];
        loop {
            let length = output.read(&mut part).map_err(Problem::failed)?;
            if length == 0 {
                break;
            }
            text.push_str(&String::from_utf8_lossy(&part[..length]));
            tell(percent(&text));
        }
    }
    let status = dism.wait().map_err(Problem::failed)?;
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

pub(super) fn read(name: &str) -> Result<Feature, Problem> {
    let text = dism(&["/Get-FeatureInfo", &format!("/FeatureName:{name}")], &|_| ())?;
    feature(&text).ok_or(Problem::Unsupported)
}

pub(super) fn set(name: &str, on: bool, tell: Tell<'_>) -> Result<(), Problem> {
    let what = if on { "/Enable-Feature" } else { "/Disable-Feature" };
    dism(&[what, &format!("/FeatureName:{name}")], tell).map(drop)
}

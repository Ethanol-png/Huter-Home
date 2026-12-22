//! "Ask Defender too": lets Microsoft Defender look at a file or folder.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use crate::outside::run;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "DefenderAnswer"))]
pub enum Answer {
    NothingFound,
    FoundSomething,
    /// Defender isn't there, is busy or gave no clear answer. Never shown as
    /// good news.
    NoAnswer,
}

/// Defender's own command-line tool, by its full path.
pub fn installed() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    // Updates put newer versions in `Platform\<version>`.
    let platform = Path::new(r"C:\ProgramData\Microsoft\Windows Defender\Platform");
    let newest = std::fs::read_dir(platform).ok().and_then(|entries| {
        entries
            .flatten()
            .map(|entry| entry.path().join("MpCmdRun.exe"))
            .filter(|path| path.is_file())
            .max_by_key(|path| version(path))
    });
    newest.or_else(|| {
        let first = PathBuf::from(r"C:\Program Files\Windows Defender\MpCmdRun.exe");
        first.is_file().then_some(first)
    })
}

/// `4.18.2300.4-0` as numbers, because as text `4.9` comes after `4.18`.
fn version(tool: &Path) -> Vec<u64> {
    let folder = tool.parent().and_then(Path::file_name).unwrap_or_default();
    folder.to_string_lossy().split(['.', '-']).map(|part| part.parse().unwrap_or(0)).collect()
}

/// Asks about one file or folder. Defender only answers: `-DisableRemediation`
/// stops it from removing anything, so that the person decides.
pub fn ask(tool: &Path, path: &Path, stop: &AtomicBool) -> io::Result<Answer> {
    let mut command = Command::new(tool);
    command.args(["-Scan", "-ScanType", "3", "-File"]);
    command.arg(crate::report::path_text(path)).arg("-DisableRemediation");
    Ok(match run(&mut command, stop)?.and_then(|output| output.status.code()) {
        Some(0) => Answer::NothingFound,
        Some(2) => Answer::FoundSomething,
        _ => Answer::NoAnswer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_versions_win_by_number() {
        let tool = |v: &str| Path::new("Platform").join(v).join("MpCmdRun.exe");
        assert!(version(&tool("4.18.2300.4-0")) > version(&tool("4.9.99.1-0")));
        assert!(version(&tool("4.18.2300.4-1")) > version(&tool("4.18.2300.4-0")));
    }
}

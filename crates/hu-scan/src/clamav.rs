//! ClamAV as an optional extra engine.
//!
//! Hüter never ships or downloads ClamAV or its signatures. If the person
//! installed it, they can switch it on for a scan. It runs as its own program
//! and reads the files itself.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use crate::outside::run;
use crate::report::{Detection, Engine, Kind};

/// Looks in the places its installer uses. `PATH` isn't searched: any program
/// could put a fake one there.
pub fn installed() -> Option<PathBuf> {
    let places: &[&str] = if cfg!(windows) {
        &[r"C:\Program Files\ClamAV\clamscan.exe"]
    } else {
        &["/usr/bin/clamscan", "/usr/local/bin/clamscan", "/opt/homebrew/bin/clamscan"]
    };
    places.iter().map(PathBuf::from).find(|path| path.is_file())
}

/// What ClamAV said.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Finished(Vec<(PathBuf, Detection)>),
    /// It ran, but some files or its signatures couldn't be read.
    Incomplete(Vec<(PathBuf, Detection)>),
    Stopped,
}

/// Scans folders and files. `database` is for tests; `None` uses the one that
/// ClamAV's own updater keeps.
pub fn scan(
    program: &Path,
    database: Option<&Path>,
    roots: &[PathBuf],
    stop: &AtomicBool,
) -> io::Result<Answer> {
    let mut command = Command::new(program);
    command.args([
        "--recursive",
        "--infected",
        "--no-summary",
        "--stdout",
        "--follow-dir-symlinks=0",
        "--follow-file-symlinks=0",
    ]);
    if let Some(database) = database {
        command.arg("--database").arg(database);
    }
    // `--` so that no file name can pass for an option.
    command.arg("--").args(roots);
    let Some(output) = run(&mut command, stop)? else {
        return Ok(Answer::Stopped);
    };
    let found = parse(&String::from_utf8_lossy(&output.stdout), roots);
    Ok(match output.status.code() {
        // 0: nothing found. 1: something found.
        Some(0 | 1) => Answer::Finished(found),
        _ => Answer::Incomplete(found),
    })
}

/// Lines look like `C:\file: Name.Of.Signature FOUND`. A file name can hold
/// almost anything, so only paths that exist below what was asked for count.
fn parse(output: &str, roots: &[PathBuf]) -> Vec<(PathBuf, Detection)> {
    output
        .lines()
        .filter_map(|line| line.trim_end().strip_suffix(" FOUND")?.rsplit_once(": "))
        .filter_map(|(path, name)| {
            let path = PathBuf::from(path);
            let ours = roots.iter().any(|root| path.starts_with(root));
            if !ours || !path.is_file() {
                return None;
            }
            let kind = if name.to_ascii_lowercase().contains("eicar") {
                Kind::Test
            } else if name.starts_with("PUA.") {
                Kind::Unwanted
            } else {
                Kind::Malware
            };
            let mut rule = name.to_owned();
            crate::protocol::clean(&mut rule);
            Some((path, Detection { engine: Engine::ClamAv, kind, rule, author: None }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_accuse_another_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        let bad = root.join("a: b.exe");
        #[cfg(windows)]
        let bad = {
            let _ = bad;
            root.join("a b.exe")
        };
        std::fs::write(&bad, "x").unwrap();
        let output = format!(
            "{}: Win.Test-1 FOUND\n/etc/passwd: Fake FOUND\n{}: Fake FOUND\nnoise\n",
            bad.display(),
            root.join("missing").display(),
        );
        let found = parse(&output, std::slice::from_ref(&root));
        assert_eq!(found.len(), 1);
        assert_eq!((&found[0].0, found[0].1.rule.as_str()), (&bad, "Win.Test-1"));
    }
}

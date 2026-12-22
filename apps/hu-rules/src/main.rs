//! Builds and checks Hüter's threat data. `rules/README.md` shows how.

mod build;
mod clean;
mod pick;
mod sources;

use std::path::PathBuf;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "\
hu-rules fetch                        download the pinned sources
hu-rules build <version> <out>        make the bundle files and an unsigned manifest
hu-rules clean <bundle> <folder>...   scan known good folders; fails on any hit

Run it from the top of the repository. Downloads go to target/rule-sources.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["fetch"] => sources::fetch(),
        ["build", version, out] => build::build(version, &PathBuf::from(out)),
        ["clean", bundle, folders @ ..] if !folders.is_empty() => {
            clean::clean(&PathBuf::from(bundle), folders)
        }
        _ => Err(HELP.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

//! The list of sources, and downloading them.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::Result;

const LIST: &str = "rules/sources.toml";
const DOWNLOADS: &str = "target/rule-sources";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    pub source: Vec<Source>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub licence: String,
    /// Set for rules kept in this repository.
    pub folder: Option<PathBuf>,
    pub url: Option<String>,
    pub commit: Option<String>,
    /// Goes into the bundle's notice in full, if the licence asks for that.
    pub licence_file: Option<PathBuf>,
    #[serde(default)]
    pub yara: Vec<YaraPath>,
    /// Lists with `<hash>;<comment>` lines.
    #[serde(default)]
    pub hashes: Vec<PathBuf>,
    /// Takes only rules whose own `license` says exactly this.
    pub only_with_licence: Option<String>,
    pub min_score: Option<i64>,
    /// Beginnings of rule names.
    #[serde(default)]
    pub leave_out: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YaraPath {
    pub path: PathBuf,
    /// `malware`, `unwanted` or `test`.
    pub kind: String,
}

impl Source {
    pub fn root(&self) -> PathBuf {
        self.folder.clone().unwrap_or_else(|| Path::new(DOWNLOADS).join(&self.name))
    }
}

pub fn read() -> Result<Vec<Source>> {
    let text = std::fs::read_to_string(LIST).map_err(|e| format!("{LIST}: {e}"))?;
    let sources: Sources = toml::from_str(&text)?;
    Ok(sources.source)
}

/// Downloads exactly the pinned commits. Git checks that the content matches
/// the commit's name.
pub fn fetch() -> Result<()> {
    for source in read()? {
        let (Some(url), Some(commit)) = (&source.url, &source.commit) else { continue };
        let folder = source.root();
        std::fs::create_dir_all(&folder)?;
        println!("{} at {commit}", source.name);
        git(&folder, &["init", "--quiet"])?;
        git(&folder, &["fetch", "--quiet", "--depth", "1", url, commit])?;
        git(&folder, &["checkout", "--quiet", "--force", "FETCH_HEAD"])?;
    }
    Ok(())
}

fn git(folder: &Path, args: &[&str]) -> Result<()> {
    let status = Command::new("git").arg("-C").arg(folder).args(args).status()?;
    if status.success() { Ok(()) } else { Err(format!("git {} failed", args[0]).into()) }
}

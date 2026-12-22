//! Puts a bundle together. See `docs/formats/rule-bundle.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use hu_scan::bundle::{HASHES, MANIFEST, NOTICE, RULES, VERSION, pack};
use hu_scan::hashes::{HashSet, from_hex, sha256, to_hex};
use hu_scan_worker::engine::{Engine, GROUP};
use hu_update::{FileEntry, Kind, Manifest};
use semver::Version;
use time::{Duration, OffsetDateTime};

use crate::Result;
use crate::pick::{Group, LeftOut};
use crate::sources::{self, Source};

/// Threat data older than this isn't worth installing.
const VALID_FOR: Duration = Duration::days(14);

pub fn build(version: &str, out: &Path) -> Result<()> {
    let version: Version = version.parse()?;
    let skip = leave_out(&fs::read_to_string("rules/leave-out.txt")?);
    let (mut rules, mut hashes, mut notice) =
        (String::new(), String::new(), String::from(NOTICE_START));
    for source in sources::read()? {
        // BTreeMap: the same input always gives the same file.
        let mut groups = BTreeMap::<&str, Group>::new();
        let mut left_out = LeftOut::default();
        for entry in &source.yara {
            let group = groups.entry(&entry.kind).or_default();
            for file in files(&source.root().join(&entry.path))? {
                // Some rule files hold bytes that aren't UTF-8 in comments.
                let text = String::from_utf8_lossy(&fs::read(&file)?).into_owned();
                group.add(&text, &source, &skip, &mut left_out);
            }
        }
        for (kind, group) in &groups {
            println!("{}: {} {kind} rules", source.name, group.len());
            if group.len() == 0 {
                return Err(format!("{} has no usable {kind} rules", source.name).into());
            }
            write!(rules, "{GROUP}{}-{kind} {kind}\n{}", source.name, group.source())?;
        }
        for (why, count) in &left_out.0 {
            println!("  left out {count}: {why}");
        }
        for list in &source.hashes {
            hashes += &fingerprints(&fs::read_to_string(source.root().join(list))?);
        }
        credit(&mut notice, &source)?;
    }
    // Harmless, and made here so that no scanner flags this source file.
    writeln!(hashes, "{} test EICAR test file", to_hex(&sha256(eicar().as_bytes())))?;

    // Refuse to write anything the app couldn't load.
    println!("{} rules in all", Engine::load(rules.as_bytes())?.len());
    println!("{} fingerprints", HashSet::parse(&hashes)?.len());

    fs::create_dir_all(out)?;
    let mut entries = Vec::new();
    for (name, content) in [
        (RULES, pack(rules.as_bytes())?),
        (HASHES, pack(hashes.as_bytes())?),
        (NOTICE, notice.into_bytes()),
    ] {
        fs::write(out.join(name), &content)?;
        entries.push(FileEntry {
            name: name.to_owned(),
            size: content.len() as u64,
            sha256: to_hex(&sha256(&content)),
        });
    }
    fs::write(out.join(VERSION), version.to_string())?;
    let now = OffsetDateTime::now_utc();
    let now = now.replace_nanosecond(0)?;
    let manifest = Manifest {
        schema: 1,
        kind: Kind::Rules,
        channel: "canary".to_owned(),
        version,
        published_at: now,
        expires_at: now + VALID_FOR,
        files: entries,
    };
    fs::write(out.join(MANIFEST), serde_json::to_vec_pretty(&manifest)?)?;
    Ok(())
}

const NOTICE_START: &str = "\
Hüter's threat data is made from the sources below. Rules were picked and put
into one file; the rules themselves weren't changed, and each keeps its author.
";

fn credit(notice: &mut String, source: &Source) -> Result<()> {
    write!(notice, "\n{}\nLicence: {}\n", source.name, source.licence)?;
    if let (Some(url), Some(commit)) = (&source.url, &source.commit) {
        writeln!(notice, "From: {url}, commit {commit}")?;
    }
    if let Some(file) = &source.licence_file {
        write!(notice, "\n{}\n", fs::read_to_string(source.root().join(file))?.trim())?;
    }
    Ok(())
}

/// The test file every antivirus program knows, in two parts so that nothing
/// flags this program for containing it.
fn eicar() -> String {
    [r"X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR", "-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*"].concat()
}

fn leave_out(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// Takes the SHA-256 lines of a `<hash>;<comment>` list. MD5 and SHA-1 are left
/// out: a harmless file could be made to have the same one.
fn fingerprints(list: &str) -> String {
    let mut lines = BTreeSet::new();
    for line in list.lines() {
        let Some((hash, comment)) = line.split_once(';') else { continue };
        let Some(sha) = from_hex(hash.trim()) else { continue };
        let name: String = comment.trim().chars().filter(|c| !c.is_control()).take(120).collect();
        let name = if name.is_empty() { "Known malware" } else { &name };
        lines.insert(format!("{} malware {name}\n", to_hex(&sha)));
    }
    lines.into_iter().collect()
}

fn files(path: &Path) -> Result<Vec<PathBuf>> {
    if path.is_file() {
        return Ok(vec![path.to_owned()]);
    }
    let mut found = Vec::new();
    let entries = fs::read_dir(path).map_err(|e| {
        format!("{}: {e}. Run `cargo run -p hu-rules -- fetch` first.", path.display())
    })?;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files(&path)?);
        } else if path.extension().is_some_and(|e| e == "yar" || e == "yara") {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_strong_fingerprints_are_taken() {
        let sha = "AB".repeat(32);
        let list = format!("# note\n{sha};Bad thing\n{};Weak\nnonsense\n", "ab".repeat(16));
        let list = fingerprints(&list);
        assert_eq!(list, format!("{} malware Bad thing\n", "ab".repeat(32)));
        assert_eq!(HashSet::parse(&list).unwrap().len(), 1);
    }
}

//! Finds files that would hurt if someone else got them: wallet seed phrases,
//! private keys, lists of passwords, scans of identity papers and tax papers.
//!
//! It only reads, and it reports which file and why, never what is in it.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

mod places;

pub use places::{Cloud, Encryption, Places, Service, drive_of, encryption};

/// Only files up to this size are read. Keys and word lists are small.
const READ_UP_TO: u64 = 256 * 1024;
/// How many found files are listed. It counts all of them.
const LISTED: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "secrets/"))]
pub enum Secret {
    /// The words that restore a crypto wallet.
    SeedPhrase,
    PrivateKey,
    PasswordList,
    IdentityPaper,
    /// Known by its name alone.
    TaxPaper,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub secret: Secret,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub found: Vec<Found>,
    /// Including those not listed.
    pub found_total: u64,
    pub looked_at: u64,
    pub unreadable_folders: u64,
    pub stopped: bool,
}

/// Looks below `folders`. Links are not followed, and files that are only in
/// the cloud are judged by their name alone.
pub fn find(folders: &[PathBuf], stop: &AtomicBool, progress: &dyn Fn(u64)) -> Search {
    let mut search = Search::default();
    let mut waiting: Vec<PathBuf> = folders.to_vec();
    waiting.reverse();
    while let Some(folder) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            search.unreadable_folders += 1;
            continue;
        };
        for entry in entries.flatten() {
            if stop.load(Ordering::Acquire) {
                search.stopped = true;
                return search;
            }
            // Doesn't follow links.
            let Ok(meta) = entry.metadata() else { continue };
            let path = entry.path();
            if meta.is_dir() {
                // Code libraries bring thousands of example keys.
                if !entry.file_name().eq_ignore_ascii_case("node_modules") {
                    waiting.push(path);
                }
            } else if meta.is_file() {
                search.looked_at += 1;
                if search.looked_at % 200 == 0 {
                    progress(search.looked_at);
                }
                let readable = meta.len() <= READ_UP_TO && !is_cloud_only(&meta);
                if let Some(secret) = judge(&path, readable) {
                    search.found_total += 1;
                    if search.found.len() < LISTED {
                        search.found.push(Found { path, secret });
                    }
                }
            }
        }
    }
    search.found.sort_by(|a, b| a.secret.cmp(&b.secret).then_with(|| a.path.cmp(&b.path)));
    search
}

#[cfg(windows)]
fn is_cloud_only(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    // Offline, recall on open, recall on data access.
    meta.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

#[cfg(not(windows))]
fn is_cloud_only(_: &fs::Metadata) -> bool {
    false
}

fn judge(path: &Path, readable: bool) -> Option<Secret> {
    let name = path.file_stem()?.to_string_lossy().to_lowercase();
    let extension =
        path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let is = |list: &[&str]| list.contains(&extension.as_str());
    if readable && is(&["", "txt", "md", "csv", "json", "log", "rtf", "pem", "key", "ppk", "asc"]) {
        let mut text = String::new();
        let file = fs::File::open(path).ok()?;
        // Not text: then it is none of these.
        if file.take(READ_UP_TO).read_to_string(&mut text).is_ok() {
            if has_private_key(&text) {
                return Some(Secret::PrivateKey);
            }
            if has_seed_phrase(&text) {
                return Some(Secret::SeedPhrase);
            }
        }
    }
    // Words of the name, so that "passport" isn't found in "passportal".
    let words = name.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty());
    let words = format!(" {} ", words.collect::<Vec<_>>().join(" "));
    let has = |list: &[&str]| list.iter().any(|word| words.contains(&format!(" {word} ")));
    if is(&["txt", "csv", "xls", "xlsx", "doc", "docx", "ods", "odt", "rtf", "pdf"])
        && has(&["password", "passwords", "passwort", "logins"])
    {
        return Some(Secret::PasswordList);
    }
    let papers = [
        "passport",
        "driver licence",
        "driver license",
        "drivers licence",
        "drivers license",
        "driving licence",
        "id card",
        "medicare card",
        "birth certificate",
    ];
    if is(&["jpg", "jpeg", "png", "heic", "tif", "tiff", "pdf"]) && has(&papers) {
        return Some(Secret::IdentityPaper);
    }
    let paper = ["pdf", "jpg", "jpeg", "png", "heic", "tif", "tiff"];
    let office = ["doc", "docx", "xls", "xlsx", "ods", "odt", "csv", "txt", "rtf"];
    (is(&paper) || is(&office))
        .then(|| is_tax_paper(&name))
        .and_then(|tax| tax.then_some(Secret::TaxPaper))
}

/// Only names that can hardly mean anything else: a lone "tax" or a lone
/// number is in too many other names.
fn is_tax_paper(name: &str) -> bool {
    // Digits stay, for the names of forms.
    let words = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let words = format!(" {} ", words.collect::<Vec<_>>().join(" "));
    [
        "tax return",
        "tax returns",
        "tax assessment",
        "notice of assessment",
        "steuererklärung",
        "steuererklaerung",
        "steuerbescheid",
        "einkommensteuererklärung",
        "einkommensteuerbescheid",
        "lohnsteuerbescheinigung",
        "form w2",
        "form w 2",
        "w2 form",
        "w 2 form",
        "form 1040",
        "form 1099",
        "1099 misc",
        "1099 nec",
        "1099 int",
        "1099 div",
    ]
    .iter()
    .any(|phrase| words.contains(&format!(" {phrase} ")))
}

fn has_private_key(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        (line.starts_with("-----BEGIN ") && line.ends_with("PRIVATE KEY-----"))
            || line == "-----BEGIN PGP PRIVATE KEY BLOCK-----"
            || line.starts_with("PuTTY-User-Key-File-")
    })
}

/// Twelve or more words from the wallet list in a row, one after another or
/// numbered. Ordinary writing has "the", "and" or "is" long before that: they
/// aren't in the list.
fn has_seed_phrase(text: &str) -> bool {
    let list = bip39::Language::English.word_list();
    let mut run = 0;
    let mut different = std::collections::HashSet::new();
    for token in text.split(|c: char| c.is_whitespace() || c == ',') {
        let word = token.trim_matches(|c: char| c.is_ascii_digit() || ".):-\"'".contains(c));
        if word.is_empty() {
            // A number in front of a word.
            continue;
        }
        // The list is sorted.
        if list.binary_search(&word).is_ok() {
            run += 1;
            different.insert(word);
        } else {
            run = 0;
            different.clear();
        }
        // The same word over and over is no phrase.
        if run >= 12 && different.len() >= 8 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up when the test runs, so that no phrase or key is in the source.
    fn phrase(separator: &str) -> String {
        let list = bip39::Language::English.word_list();
        (0..12).map(|i| list[i * 137]).collect::<Vec<_>>().join(separator)
    }

    fn found(files: &[(&str, String)]) -> Vec<(String, Secret)> {
        let temp = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let path = temp.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let search = find(&[temp.path().to_owned()], &AtomicBool::new(false), &|_| {});
        assert_eq!(
            search.looked_at,
            files.iter().filter(|f| !f.0.starts_with("node_")).count() as u64
        );
        let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
        search.found.iter().map(|f| (name(&f.path), f.secret)).collect()
    }

    #[test]
    fn each_kind_is_found() {
        let key = format!("-----BEGIN OPENSSH {} KEY-----\nabc\n", "PRIVATE");
        let numbered: String =
            phrase("\n").lines().enumerate().map(|(i, w)| format!("{}. {w}\n", i + 1)).collect();
        assert_eq!(
            found(&[
                ("wallet.txt", phrase(" ")),
                ("backup", numbered),
                ("id_ed25519", key.clone()),
                ("My Passwords 2026.xlsx", String::new()),
                ("scan/Passport_Sam.jpg", String::new()),
                ("node_modules/x/test.pem", key),
            ]),
            [
                ("backup".to_owned(), Secret::SeedPhrase),
                ("wallet.txt".to_owned(), Secret::SeedPhrase),
                ("id_ed25519".to_owned(), Secret::PrivateKey),
                ("My Passwords 2026.xlsx".to_owned(), Secret::PasswordList),
                ("Passport_Sam.jpg".to_owned(), Secret::IdentityPaper),
            ]
        );
    }

    #[test]
    fn ordinary_files_are_not() {
        let prose = "You can then use the new code and add more of it when you like. ".repeat(20);
        assert_eq!(
            found(&[
                ("notes.txt", prose),
                ("repeat.txt", "zoo ".repeat(40)),
                ("short.txt", phrase(" ").split(' ').take(11).collect::<Vec<_>>().join(" ")),
                ("public.pem", "-----BEGIN PUBLIC KEY-----".to_owned()),
                ("passportal.pdf", String::new()),
                ("password-manager-setup.exe", String::new()),
            ]),
            []
        );
    }

    #[test]
    fn tax_papers_are_known_by_their_name() {
        let names = [
            "Tax Return 2025.pdf",
            "2025_tax-returns.xlsx",
            "Notice of Assessment.pdf",
            "Steuerbescheid 2024.PDF",
            "Form W-2.pdf",
            "1099-MISC.jpg",
        ];
        for name in names {
            assert_eq!(judge(Path::new(name), false), Some(Secret::TaxPaper), "{name}");
        }
    }

    #[test]
    fn ordinary_names_are_not_tax_papers() {
        let names = [
            "IMG_1099.jpg",
            "W2.jpg",
            "syntax return.pdf",
            "taxi returns.pdf",
            "return policy.pdf",
            "carpet tax.docx",
            "tax tips.txt",
            "taxonomy assessment.pdf",
            "tax return calculator.exe",
        ];
        for name in names {
            assert_eq!(judge(Path::new(name), false), None, "{name}");
        }
    }

    /// A file that is only in the cloud is passed as not readable.
    #[test]
    fn a_file_that_must_not_be_opened_is_judged_by_its_name_alone() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tax return.txt");
        fs::write(&path, phrase(" ")).unwrap();
        assert_eq!(judge(&path, false), Some(Secret::TaxPaper));
        assert_eq!(judge(&path, true), Some(Secret::SeedPhrase));
    }

    #[test]
    fn stop_stops() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("a"), "a").unwrap();
        assert!(find(&[temp.path().to_owned()], &AtomicBool::new(true), &|_| {}).stopped);
    }
}

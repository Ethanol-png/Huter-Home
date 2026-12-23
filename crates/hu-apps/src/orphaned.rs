//! Which unused folders may be moved away.
//!
//! [`crate::unused`] lists folders that nothing seems to use. That is a reason
//! to look, not proof, so only a few of them may be moved: folders in the
//! person's own app data that hold libraries and nothing that runs by itself,
//! and that pass every check here. Anything that can't be checked rules a
//! folder out. Nothing here changes anything.

use std::fs::{self, Metadata, OpenOptions};
use std::path::{Path, PathBuf};

use hu_cleaner::{Locations, path_serde};

use crate::unused;

/// Files that other programs load.
const LIBRARIES: &[&str] = &["acm", "ax", "dll", "node", "pyd"];
/// Files that can be started. A folder with one needs more proof than Hüter
/// has, so it stays.
const RUNS: &[&str] = &[
    "appx", "bat", "cmd", "com", "cpl", "drv", "exe", "hta", "jar", "js", "jse", "msi", "msix",
    "ocx", "ps1", "py", "scr", "sys", "vbs", "wsf",
];
/// What a person may have made or can't get back: documents, pictures, music,
/// archives, databases, saved games and keys.
const THEIRS: &[&str] = &[
    "7z", "accdb", "avi", "bak", "cr2", "db", "doc", "docx", "eml", "flac", "gif", "jpeg", "jpg",
    "kdbx", "key", "m4a", "mdb", "mkv", "mov", "mp3", "mp4", "msg", "nef", "odp", "ods", "odt",
    "ost", "p12", "pdf", "pem", "pfx", "ppk", "ppt", "pptx", "psd", "pst", "rar", "raw", "sav",
    "save", "sqlite", "sqlite3", "wallet", "wav", "xls", "xlsx", "zip",
];
/// Folder names that say another program may load what is inside, without
/// Windows having any record of it.
const PLUGINS: &[&str] =
    &["addin", "add-in", "addon", "add-on", "codec", "extension", "filter", "plugin", "vst"];
/// A folder with more in it than this isn't judged.
const MOST_ENTRIES: usize = 2000;

/// What only Windows can say about a file.
pub struct Ask<'a> {
    /// Who the file's version information says made it.
    pub maker: &'a dyn Fn(&Path) -> Option<String>,
    /// Who signed each file, empty where nobody did. `None` if Windows
    /// couldn't say.
    pub signers: &'a dyn Fn(&[PathBuf]) -> Option<Vec<String>>,
    /// Whether a program has the file loaded or open, or that can't be told.
    pub in_use: &'a dyn Fn(&Path) -> bool,
}

/// A folder that may be moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orphan {
    pub folder: PathBuf,
    pub bytes: u64,
    /// All its files.
    pub files: u64,
}

/// The folders of `search` that may be moved. None may if any place that could
/// name a folder wasn't checked.
pub fn find(search: &unused::Search, locations: &Locations, ask: &Ask<'_>) -> Vec<Orphan> {
    if !search.not_checked.is_empty() {
        return Vec::new();
    }
    let own: Vec<PathBuf> = [&locations.local_app_data, &locations.roaming_app_data]
        .into_iter()
        .flatten()
        .map(|base| PathBuf::from(path_serde::readable(base)))
        .collect();
    search
        .folders
        .iter()
        .map(|unused| PathBuf::from(&unused.folder))
        .filter(|folder| own.iter().any(|base| folder.starts_with(base) && folder != base))
        .filter_map(|folder| judge(folder, ask))
        .collect()
}

fn judge(folder: PathBuf, ask: &Ask<'_>) -> Option<Orphan> {
    let files = contents(&folder)?;
    let mut libraries = Vec::new();
    let mut bytes = 0;
    for (path, length) in &files {
        bytes += length;
        let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if RUNS.contains(&kind.as_str()) || THEIRS.contains(&kind.as_str()) {
            return None;
        }
        if LIBRARIES.contains(&kind.as_str()) {
            libraries.push(path.clone());
        }
    }
    // Every library has to say who made it, and none may be Microsoft's.
    let someone_else = |library: &PathBuf| {
        (ask.maker)(library).is_some_and(|maker| !maker.trim().is_empty() && !microsoft(&maker))
    };
    if libraries.is_empty()
        || !libraries.iter().all(someone_else)
        || libraries.iter().any(|library| (ask.in_use)(library))
    {
        return None;
    }
    let signers = (ask.signers)(&libraries)?;
    if signers.len() != libraries.len() || signers.iter().any(|signer| microsoft(signer)) {
        return None;
    }
    Some(Orphan { folder, bytes, files: files.len() as u64 })
}

fn microsoft(name: &str) -> bool {
    name.to_lowercase().contains("microsoft")
}

/// Every file below the folder with its size. `None` if any of it can't be
/// read, is a link, or may be loaded by another program as a plug-in.
fn contents(folder: &Path) -> Option<Vec<(PathBuf, u64)>> {
    if is_link(&fs::symlink_metadata(folder).ok()?) {
        return None;
    }
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    let mut entries = 0;
    while let Some(next) = folders.pop() {
        let name = next.file_name()?.to_string_lossy().to_lowercase();
        if PLUGINS.iter().any(|plugin| name.contains(plugin)) {
            return None;
        }
        for entry in fs::read_dir(&next).ok()? {
            let path = entry.ok()?.path();
            let metadata = fs::symlink_metadata(&path).ok()?;
            entries += 1;
            if is_link(&metadata) || entries > MOST_ENTRIES {
                return None;
            }
            if metadata.is_dir() {
                folders.push(path);
            } else {
                files.push((path, metadata.len()));
            }
        }
    }
    Some(files)
}

/// A link, or on Windows anything else that leads elsewhere, such as a junction
/// or a file that is only in the cloud.
fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

/// Whether a program has this file loaded or open. Windows lets nobody write to
/// a program file that is loaded, so asking to write tells. Nothing is written.
pub fn in_use(path: &Path) -> bool {
    OpenOptions::new().write(true).open(path).is_err()
}

/// Who signed each file, as Windows sees it, also by a signature kept in
/// Windows' own lists. `None` if it couldn't say, or away from Windows.
pub fn signers(files: &[PathBuf]) -> Option<Vec<String>> {
    #[cfg(windows)]
    return crate::windows::signers(files);
    #[cfg(not(windows))]
    {
        let _ = files;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unused::{Search, Unused};

    fn file(folder: &Path, name: &str) -> PathBuf {
        fs::create_dir_all(folder).unwrap();
        let path = folder.join(name);
        fs::write(&path, b"harmless").unwrap();
        path
    }

    fn search(folders: &[&Path], not_checked: &[&str]) -> Search {
        Search {
            folders: folders
                .iter()
                .map(|folder| Unused {
                    folder: path_serde::readable(folder),
                    bytes: 0,
                    programs: 1,
                    newest: 0,
                })
                .collect(),
            not_checked: not_checked.iter().map(|&what| what.to_owned()).collect(),
        }
    }

    /// A pretend library "says" who made it by its name.
    fn says(library: &Path) -> Option<String> {
        let name = library.file_name()?.to_string_lossy().into_owned();
        Some(name.strip_prefix("by ")?.split('.').next()?.to_owned())
    }

    fn unsigned(files: &[PathBuf]) -> Option<Vec<String>> {
        Some(vec![String::new(); files.len()])
    }

    fn moved(search: &Search, locations: &Locations, ask: &Ask<'_>) -> Vec<String> {
        find(search, locations, ask)
            .iter()
            .map(|orphan| orphan.folder.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn pc() -> (tempfile::TempDir, Locations, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let locations = Locations::below(&root.path().canonicalize().unwrap());
        let local = locations.local_app_data.clone().unwrap();
        (root, locations, local)
    }

    #[test]
    fn only_quiet_libraries_of_a_known_maker_in_the_persons_own_app_data_may_go() {
        let (_root, locations, local) = pc();
        let good = local.join("Old Toolkit");
        file(&good, "by Contoso.dll");
        file(&good.join("data"), "settings.ini");

        let mut others = Vec::new();
        let mut other = |name: &str, files: &[&str]| {
            let folder = local.join(name);
            for name in files {
                file(&folder, name);
            }
            others.push(folder);
        };
        other("Has Program", &["by Contoso.dll", "run.EXE"]);
        other("Has Script", &["by Contoso.dll", "start.cmd"]);
        other("Has Saves", &["by Contoso.dll", "slot1.sav"]);
        other("Has Keys", &["by Contoso.dll", "server.pem"]);
        other("No Libraries", &["settings.ini"]);
        other("No Maker", &["by Contoso.dll", "unnamed.dll"]);
        other("Microsofts", &["by Microsoft Corporation.dll"]);
        other("Audio Plugins", &["by Contoso.dll"]);
        let deep = local.join("Has Addins");
        file(&deep.join("Addins"), "by Contoso.dll");
        others.push(deep);
        // Program Files is only ever listed.
        let shared = locations.program_files[0].join("Old Shared");
        file(&shared, "by Contoso.dll");
        others.push(shared);

        let folders: Vec<&Path> =
            std::iter::once(&good).chain(&others).map(PathBuf::as_path).collect();
        let ask = Ask { maker: &says, signers: &unsigned, in_use: &in_use };
        assert_eq!(moved(&search(&folders, &[]), &locations, &ask), ["Old Toolkit"]);
        let orphan = &find(&search(&folders, &[]), &locations, &ask)[0];
        assert_eq!((orphan.files, orphan.bytes), (2, 16));

        // Anything that couldn't be checked stops all of it.
        assert!(moved(&search(&folders, &["services"]), &locations, &ask).is_empty());
    }

    #[test]
    fn a_loaded_library_or_a_signature_of_microsofts_rules_a_folder_out() {
        let (_root, locations, local) = pc();
        let folder = local.join("Old Toolkit");
        file(&folder, "by Contoso.dll");
        let found = search(&[&folder], &[]);
        let check = |signers: &dyn Fn(&[PathBuf]) -> Option<Vec<String>>,
                     in_use: &dyn Fn(&Path) -> bool| {
            moved(&found, &locations, &Ask { maker: &says, signers, in_use }).len()
        };
        let free = |_: &Path| false;
        let signed_by =
            |who: &'static str| move |files: &[PathBuf]| Some(vec![who.to_owned(); files.len()]);

        assert_eq!(check(&signed_by("CN=Contoso"), &free), 1);
        assert_eq!(check(&signed_by("CN=Microsoft Windows, O=Microsoft Corporation"), &free), 0);
        assert_eq!(check(&|_| None, &free), 0, "a signature that can't be read");
        assert_eq!(check(&|_| Some(Vec::new()), &free), 0, "an answer that is short");
        assert_eq!(check(&unsigned, &|_| true), 0, "loaded");
    }

    #[test]
    fn a_file_that_cant_be_written_to_counts_as_in_use() {
        let (_root, _, local) = pc();
        let path = file(&local.join("Kit"), "a.dll");
        assert!(!in_use(&path));
        assert_eq!(fs::read(&path).unwrap(), b"harmless", "nothing is written");
        assert!(in_use(&local.join("Kit").join("missing.dll")));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_anywhere_inside_rules_a_folder_out() {
        let (_root, locations, local) = pc();
        let folder = local.join("Old Toolkit");
        file(&folder, "by Contoso.dll");
        std::os::unix::fs::symlink(&locations.personal[0], folder.join("mine")).unwrap();
        let ask = Ask { maker: &says, signers: &unsigned, in_use: &in_use };
        assert!(moved(&search(&[&folder], &[]), &locations, &ask).is_empty());
    }
}

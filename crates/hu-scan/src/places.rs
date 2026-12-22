//! Where to look.

use std::path::{Path, PathBuf};

/// The well-known folders a quick scan starts from. The app fills them in with
/// what Windows says.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub local_app_data: Option<PathBuf>,
    pub roaming_app_data: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub windows: Option<PathBuf>,
    /// Desktop, Downloads and so on.
    pub personal: Vec<PathBuf>,
    /// Programs that start with Windows or are running now.
    pub programs: Vec<PathBuf>,
}

/// A quick scan: what starts with Windows, what runs now, and the folders that
/// malware is dropped into. Folders that don't exist are left out later.
pub fn quick(known: &Known) -> Vec<PathBuf> {
    const STARTUP: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";
    let below = |base: &Option<PathBuf>, path: &str| base.as_ref().map(|b| b.join(path));
    let mut places = known.programs.clone();
    places.extend(below(&known.roaming_app_data, STARTUP));
    places.extend(below(&known.program_data, STARTUP));
    places.extend(below(&known.local_app_data, "Temp"));
    places.extend(below(&known.windows, "Temp"));
    places.extend(below(&known.windows, r"System32\Tasks"));
    let quick = ["Desktop", "Downloads"];
    places.extend(
        known
            .personal
            .iter()
            .filter(|p| {
                p.file_name().is_some_and(|n| quick.iter().any(|q| n.eq_ignore_ascii_case(q)))
            })
            .cloned(),
    );
    let mut seen = std::collections::HashSet::new();
    places.retain(|place| seen.insert(place.clone()));
    places
}

/// The program at the start of a command line, as Windows would find it:
/// quoted, or the shortest run of words that is a file.
pub fn program_in(command: &str, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let path = PathBuf::from(rest.split('"').next()?);
        return is_file(&path).then_some(path);
    }
    let ends = command.match_indices(' ').map(|(at, _)| at).chain([command.len()]);
    ends.map(|end| &command[..end]).find_map(|text| {
        [text.to_owned(), format!("{text}.exe")]
            .into_iter()
            .map(PathBuf::from)
            .find(|path| path.is_absolute() && is_file(path))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_in_a_command_line() {
        let folder = if cfg!(windows) { r"C:\My Apps" } else { "/My Apps" };
        let app = Path::new(folder).join("a.exe");
        let text = app.display().to_string();
        let exists = |path: &Path| path == app;
        assert_eq!(program_in(&format!("\"{text}\" --quiet"), exists), Some(app.clone()));
        assert_eq!(program_in(&format!("{text} --quiet"), exists), Some(app.clone()));
        let short = text.trim_end_matches(".exe");
        assert_eq!(program_in(short, exists), Some(app.clone()));
        assert_eq!(program_in("a.exe", exists), None, "not a full path");
        assert_eq!(program_in("", exists), None);
    }

    #[test]
    fn a_quick_scan_names_each_place_once() {
        let known = Known {
            personal: vec!["/u/Desktop".into(), "/u/Documents".into(), "/u/Downloads".into()],
            programs: vec!["/a".into(), "/a".into()],
            ..Known::default()
        };
        let places = quick(&known);
        assert_eq!(places, ["/a", "/u/Desktop", "/u/Downloads"].map(PathBuf::from));
    }
}

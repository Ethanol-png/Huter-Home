//! The names an app goes by, to find its folders and registry keys.

/// Never the name of one app's own folder or key.
const GENERIC: &[&str] = &[
    "app",
    "apps",
    "application",
    "bin",
    "classes",
    "clients",
    "common",
    "common files",
    "config",
    "current",
    "data",
    "drivers",
    "games",
    "microsoft",
    "policies",
    "program files",
    "programs",
    "setup",
    "software",
    "system",
    "temp",
    "tools",
    "update",
    "updater",
    "windows",
    "wow6432node",
    "x64",
    "x86",
];

/// How a publisher's name ends on paper, but not as a folder.
const COMPANY: &[&str] = &[
    "inc",
    "incorporated",
    "llc",
    "ltd",
    "limited",
    "gmbh",
    "ag",
    "ab",
    "bv",
    "b.v",
    "sa",
    "s.a",
    "sas",
    "srl",
    "corp",
    "corporation",
    "co",
    "company",
    "foundation",
    "team",
    "software",
    "technologies",
];

/// The app's name without version and processor type, as its folders have it:
/// "7-Zip 24.08 (x64)" becomes "7-Zip".
pub fn plain(name: &str) -> String {
    let mut text = name.to_owned();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let (Some(start), Some(end)) = (text.find(open), text.find(close)) {
            if start > end {
                break;
            }
            text.replace_range(start..=end, " ");
        }
    }
    let mut words: Vec<&str> = text.split_whitespace().collect();
    while words.len() > 1 && words.last().is_some_and(|word| is_version_or_type(word)) {
        words.pop();
    }
    words.join(" ")
}

fn is_version_or_type(word: &str) -> bool {
    let word = word.to_lowercase();
    if ["-", "version", "x64", "x86", "arm64", "64-bit", "32-bit", "win64", "win32"]
        .contains(&word.as_str())
    {
        return true;
    }
    // "Fallout 4" is a name, "GIMP 2.10" isn't: a lone number stays.
    let number = word.strip_prefix('v').unwrap_or(&word);
    number.contains('.')
        && number.starts_with(|c: char| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// "Google LLC" becomes "Google".
pub fn publisher(name: &str) -> String {
    let mut words: Vec<&str> = name.split([' ', ',']).filter(|word| !word.is_empty()).collect();
    let is_company =
        |word: &&str| COMPANY.contains(&word.trim_end_matches('.').to_lowercase().as_str());
    while words.len() > 1 && words.last().is_some_and(is_company) {
        words.pop();
    }
    words.join(" ")
}

/// Where an app usually keeps things, below a folder for all apps or below
/// `HKEY_CURRENT_USER\Software`: `[name]` and `[publisher, name]`.
pub fn places(app: &str, by: Option<&str>) -> Vec<Vec<String>> {
    let full = plain(app);
    let publisher = by.map(publisher).unwrap_or_default();
    let mut places = vec![vec![full.clone()]];
    if !publisher.is_empty() {
        places.push(vec![publisher.clone(), full.clone()]);
        // "Google Chrome" by Google is in `Google\Chrome`. The short name alone
        // could be anything, so it only counts below the publisher.
        let start = full.get(..publisher.len()).unwrap_or_default();
        if start.eq_ignore_ascii_case(&publisher) {
            let short = full[publisher.len()..].trim();
            if !short.is_empty() {
                places.push(vec![publisher, short.to_owned()]);
            }
        }
    }
    places.retain(|place| place.iter().all(|name| is_usable(name)));
    places
}

fn is_usable(name: &str) -> bool {
    name.chars().count() >= 3
        && !GENERIC.contains(&name.to_lowercase().as_str())
        && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_processor_types_are_not_part_of_a_name() {
        for (written, expected) in [
            ("7-Zip 24.08 (x64)", "7-Zip"),
            ("Notepad++ (64-bit x64)", "Notepad++"),
            ("Mozilla Firefox (x64 en-GB)", "Mozilla Firefox"),
            ("GIMP 2.10.36", "GIMP"),
            ("Python 3.12.1 (64-bit)", "Python"),
            ("Paint Tool v1.2 - x64", "Paint Tool"),
            ("Fallout 4", "Fallout 4"),
            ("Paint.NET", "Paint.NET"),
            ("2.0", "2.0"),
        ] {
            assert_eq!(plain(written), expected);
        }
    }

    #[test]
    fn publishers_are_folders_without_their_legal_form() {
        assert_eq!(publisher("Google LLC"), "Google");
        assert_eq!(publisher("Valve Corporation"), "Valve");
        assert_eq!(publisher("Adobe Systems, Inc."), "Adobe Systems");
        assert_eq!(publisher("Limited"), "Limited");
    }

    #[test]
    fn a_short_name_only_counts_below_its_publisher() {
        let owned = |place: &[&str]| place.iter().map(|name| (*name).to_owned()).collect();
        let expected: Vec<Vec<String>> = vec![
            owned(&["Google Chrome"]),
            owned(&["Google", "Google Chrome"]),
            owned(&["Google", "Chrome"]),
        ];
        assert_eq!(places("Google Chrome", Some("Google LLC")), expected);
    }

    #[test]
    fn names_that_could_mean_anything_are_left_out() {
        for name in ["App", "R", "Microsoft", "..", "a\\b", "Common Files", "x64"] {
            assert!(places(name, None).is_empty(), "{name}");
        }
        assert_eq!(places("Reader", Some("Microsoft Corporation")).len(), 1);
    }
}

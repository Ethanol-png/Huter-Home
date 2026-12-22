//! Remote-control and spying tools, by the names of their programs and apps.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub enum ToolKind {
    /// Lets someone help from afar. Fine if the person set it up.
    Remote,
    /// Made to watch someone secretly.
    Spying,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub struct Tool {
    pub kind: ToolKind,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Known {
    remote: Vec<Marks>,
    spying: Vec<Marks>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marks {
    name: String,
    programs: Vec<String>,
    apps: Vec<String>,
}

#[expect(clippy::expect_used, reason = "the file is part of the program, and a test reads it")]
static KNOWN: LazyLock<Known> =
    LazyLock::new(|| toml::from_str(include_str!("tools.toml")).expect("tools.toml is valid"));

/// The tools among running `programs` (paths or file names) and installed
/// `apps` (their names as Windows lists them).
pub fn find<'a>(
    programs: impl IntoIterator<Item = &'a str>,
    apps: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<Tool> {
    let programs: BTreeSet<String> = programs
        .into_iter()
        .map(|path| path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase())
        .collect();
    let apps: Vec<String> = apps.into_iter().map(str::to_lowercase).collect();
    let is_here = |marks: &&Marks| {
        marks.programs.iter().any(|program| programs.contains(program))
            || marks.apps.iter().any(|name| {
                let name = name.to_lowercase();
                apps.iter().any(|app| starts_with_words(app, &name))
            })
    };
    let of = |kind, list: &'static [Marks]| {
        list.iter().filter(is_here).map(move |m| Tool { kind, name: m.name.clone() })
    };
    of(ToolKind::Remote, &KNOWN.remote).chain(of(ToolKind::Spying, &KNOWN.spying)).collect()
}

/// "Syncro 1.2" starts with "Syncro", "Syncrotron" doesn't.
fn starts_with_words(text: &str, words: &str) -> bool {
    text.strip_prefix(words)
        .is_some_and(|rest| rest.chars().next().is_none_or(|next| !next.is_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_belongs_to_one_tool() {
        let mut seen = BTreeSet::new();
        for marks in KNOWN.remote.iter().chain(&KNOWN.spying) {
            for mark in marks.programs.iter().chain(&marks.apps) {
                assert!(seen.insert(mark.to_lowercase()), "{mark} is listed twice");
            }
            for program in &marks.programs {
                assert_eq!(*program, program.to_lowercase());
                assert!(program.ends_with(".exe"), "{program}");
            }
        }
    }

    #[test]
    fn tools_are_found_running_or_installed() {
        let names = |found: BTreeSet<Tool>| found.into_iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(names(find([r"C:\Users\sam\Downloads\AnyDesk.exe"], [])), ["AnyDesk"]);
        assert_eq!(names(find([], ["TeamViewer (64 bit)", "Syncrotron"])), ["TeamViewer"]);
        assert_eq!(names(find([r"C:\Windows\explorer.exe"], ["7-Zip 26.00"])), [""; 0]);
        assert_eq!(find([], ["Hoverwatch"]).first().unwrap().kind, ToolKind::Spying);
    }
}

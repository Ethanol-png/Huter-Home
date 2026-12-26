//! Remote-control and spying tools, by the names of their programs and apps.

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use hu_core::{Area, Check, Evidence, Finding, Module, Status, TextRef};
use hu_sysinfo::probe::{Probe, Read};
use serde::{Deserialize, Serialize};

use crate::look;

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

/// The tools that are running or installed now.
fn on_this_pc(probe: &dyn Probe) -> Read<BTreeSet<Tool>> {
    let programs = look::programs(probe)?;
    let apps = look::installed_apps(probe)?;
    let paths = programs.iter().map(|program| program.path.as_str());
    Ok(find(paths, apps.iter().map(String::as_str)))
}

/// What is already here. The watcher only speaks of tools that are new, so
/// without this a tool that came before Hüter would never be mentioned.
pub struct ToolsCheck(pub Arc<dyn Probe>);

impl Check for ToolsCheck {
    fn id(&self) -> &str {
        "watch.tools"
    }

    fn module(&self) -> Module {
        Module::Scan
    }

    fn area(&self) -> Area {
        Area::Protection
    }

    fn run(&self) -> Finding {
        let finding = |status, text: TextRef| {
            Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let Ok(found) = on_this_pc(&*self.0) else {
            return finding(Status::Unknown, "watch.tools.unknown".into());
        };
        let names = |kind| {
            let names =
                found.iter().filter(|tool| tool.kind == kind).map(|tool| tool.name.as_str());
            names.collect::<Vec<_>>().join(", ")
        };
        // A tool made to spy matters more than any made to help.
        let (spying, remote) = (names(ToolKind::Spying), names(ToolKind::Remote));
        let (status, id, tools) = if !spying.is_empty() {
            (Status::Attention, "watch.tools.spying", spying)
        } else if !remote.is_empty() {
            (Status::Info, "watch.tools.remote", remote)
        } else {
            return finding(Status::Good, "watch.tools.none".into());
        };
        finding(status, TextRef::new(id).with("tools", &tools))
            .with_evidence(Evidence::private("Found", tools))
    }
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

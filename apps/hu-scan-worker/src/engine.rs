//! YARA rules, through VirusTotal's `yara-x`.

use std::collections::BTreeMap;
use std::time::Duration;

use hu_scan::{Detection, Engine as Name, Kind};
use yara_x::errors::ScanError;
use yara_x::{Compiler, MetaValue, Rules, Scanner};

/// Starts a group of rules in a rule file:
/// `//@ group <name> <malware|unwanted|test>`.
pub const GROUP: &str = "//@ group ";

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("the rules aren't text")]
    NotText,
    #[error("line {0}: a group needs a name and a kind")]
    BadGroup(usize),
    #[error("rules outside a group")]
    NoGroup,
    #[error("group {group}: {error}")]
    Rule { group: String, error: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ScanFailure {
    TimedOut,
    Other(String),
}

pub struct Engine {
    rules: Rules,
    kinds: BTreeMap<String, Kind>,
    count: usize,
}

/// One group's rules.
pub struct Group<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub source: &'a str,
}

/// Splits a rule file into its groups.
pub fn groups(text: &str) -> Result<Vec<Group<'_>>, LoadError> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    let mut start = 0;
    let mut at = 0;
    for (number, line) in text.split_inclusive('\n').enumerate() {
        if let Some(header) = line.strip_prefix(GROUP) {
            let mut words = header.split_whitespace();
            let (name, kind) = match (words.next(), words.next(), words.next()) {
                (Some(name), Some("malware"), None) => (name, Kind::Malware),
                (Some(name), Some("unwanted"), None) => (name, Kind::Unwanted),
                (Some(name), Some("test"), None) => (name, Kind::Test),
                _ => return Err(LoadError::BadGroup(number + 1)),
            };
            close(&mut groups, &text[start..at])?;
            start = at + line.len();
            groups.push(Group { name, kind, source: "" });
        }
        at += line.len();
    }
    close(&mut groups, &text[start..])?;
    Ok(groups)
}

fn close<'a>(groups: &mut [Group<'a>], source: &'a str) -> Result<(), LoadError> {
    match groups.last_mut() {
        Some(group) => group.source = source,
        None if source.trim().is_empty() => {}
        None => return Err(LoadError::NoGroup),
    }
    Ok(())
}

/// A compiler with the settings Hüter uses everywhere. Nothing in a rule can
/// read other files.
pub fn compiler() -> Compiler<'static> {
    let mut compiler = Compiler::new();
    compiler.enable_includes(false).relaxed_re_syntax(true);
    compiler.switch_all_warnings(false);
    compiler
}

impl Engine {
    pub fn load(source: &[u8]) -> Result<Self, LoadError> {
        let text = std::str::from_utf8(source).map_err(|_| LoadError::NotText)?;
        let mut compiler = compiler();
        let mut kinds = BTreeMap::new();
        for group in groups(text)? {
            compiler.new_namespace(group.name);
            compiler.add_source(group.source).map_err(|error| LoadError::Rule {
                group: group.name.to_owned(),
                error: error.to_string(),
            })?;
            kinds.insert(group.name.to_owned(), group.kind);
        }
        let rules = compiler.build();
        let count = rules.iter().len();
        Ok(Self { rules, kinds, count })
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn scan(&self, content: &[u8], limit: Duration) -> Result<Vec<Detection>, ScanFailure> {
        let mut scanner = Scanner::new(&self.rules);
        scanner.set_timeout(limit).max_matches_per_pattern(1000).fast_scan(true);
        let results = scanner.scan(content).map_err(|error| match error {
            ScanError::Timeout => ScanFailure::TimedOut,
            other => ScanFailure::Other(other.to_string()),
        })?;
        Ok(results
            .matching_rules()
            .map(|rule| Detection {
                engine: Name::Rules,
                kind: self.kinds.get(rule.namespace()).copied().unwrap_or(Kind::Malware),
                rule: rule.identifier().to_owned(),
                author: rule.metadata().find_map(|(name, value)| match (name, value) {
                    ("author", MetaValue::String(author)) => Some(author.to_owned()),
                    _ => None,
                }),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "//@ group ours malware
rule bad { meta: author = \"Sam\" strings: $a = \"very bad\" condition: $a }
//@ group pushy unwanted
rule bad { strings: $a = \"toolbar\" condition: $a }
";
    const LIMIT: Duration = Duration::from_secs(10);

    #[test]
    fn says_which_rule_whose_and_how_bad() {
        let engine = Engine::load(RULES.as_bytes()).unwrap();
        assert_eq!(engine.len(), 2);
        assert_eq!(engine.scan(b"fine", LIMIT).unwrap(), []);
        let found = engine.scan(b"a very bad toolbar", LIMIT).unwrap();
        let mut found: Vec<_> = found.iter().map(|d| (d.kind, d.author.as_deref())).collect();
        found.sort();
        assert_eq!(found, [(Kind::Unwanted, None), (Kind::Malware, Some("Sam"))]);
    }

    #[test]
    fn refuses_damaged_or_sneaky_rules() {
        for source in [
            "rule loose { condition: true }",
            "//@ group x\nrule a { condition: true }",
            "//@ group x malware\nrule a { condition: ",
            "//@ group x malware\ninclude \"/etc/passwd\"",
        ] {
            assert!(Engine::load(source.as_bytes()).is_err(), "{source}");
        }
        assert!(Engine::load(&[0xff]).is_err());
    }

    #[test]
    fn a_slow_rule_is_stopped() {
        let slow = "//@ group x malware
rule slow { condition: for all i in (0..100000000000) : (uint8(i % 10) == 0) }";
        let engine = Engine::load(slow.as_bytes()).unwrap();
        let answer = engine.scan(&[0; 100], Duration::from_secs(1));
        assert_eq!(answer, Err(ScanFailure::TimedOut));
    }
}

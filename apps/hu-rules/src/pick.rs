//! Chooses which rules of a source to take, and why not the others.

use std::collections::{BTreeMap, BTreeSet};

use hu_scan_worker::engine::compiler;
use yara_x_parser::ast::{AST, MetaValue, RuleFlags, WithSpan as _};

use crate::sources::Source;

/// Why rules were left out, with how many.
#[derive(Debug, Default)]
pub struct LeftOut(pub BTreeMap<&'static str, usize>);

impl LeftOut {
    fn add(&mut self, why: &'static str) {
        *self.0.entry(why).or_default() += 1;
    }
}

/// Collects one group: a name can only be used once.
#[derive(Default)]
pub struct Group {
    imports: BTreeSet<String>,
    names: BTreeSet<String>,
    rules: String,
}

impl Group {
    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn source(&self) -> String {
        let imports: String = self.imports.iter().map(|i| format!("import \"{i}\"\n")).collect();
        imports + &self.rules
    }

    /// Adds the rules of one file that pass `source`'s conditions.
    pub fn add(&mut self, file: &str, source: &Source, skip: &BTreeSet<String>, out: &mut LeftOut) {
        let ast = AST::from(file);
        let imports: Vec<&str> = ast.imports().map(|import| import.module_name).collect();
        let header: String = imports.iter().map(|i| format!("import \"{i}\"\n")).collect();
        for rule in ast.rules() {
            let name = rule.identifier.name;
            if let Err(why) = wanted(name, rule.meta.as_deref().unwrap_or_default(), source) {
                out.add(why);
                continue;
            }
            if skip.contains(&format!("{}/{name}", source.name)) {
                out.add("flagged a harmless file");
                continue;
            }
            if rule.flags.intersects(RuleFlags::Private | RuleFlags::Global) {
                out.add("doesn't work on its own");
                continue;
            }
            let start = rule.identifier.span().start();
            let Some(end) = closing_brace(file, rule.condition.span().end()) else {
                out.add("couldn't be read");
                continue;
            };
            let text = format!("rule {}", &file[start..end]);
            // On its own: a rule that needs another rule, a file name or a
            // module we don't have doesn't work here.
            if !stands_alone(&format!("{header}{text}\n")) {
                out.add("doesn't work on its own");
                continue;
            }
            if !self.names.insert(name.to_owned()) {
                out.add("same name as another");
                continue;
            }
            self.imports.extend(imports.iter().map(|&i| i.to_owned()));
            self.rules.push_str(&text);
            self.rules.push('\n');
        }
    }
}

/// Where a rule ends. Between its condition and its `}` there can only be
/// spaces, comments and the condition's own closing parentheses.
fn closing_brace(file: &str, mut at: usize) -> Option<usize> {
    loop {
        let rest = file.get(at..)?;
        at += if rest.starts_with("//") {
            rest.find('\n')?
        } else if rest.starts_with("/*") {
            rest.find("*/")? + 2
        } else {
            match rest.chars().next()? {
                '}' => return Some(at + 1),
                c if c.is_whitespace() || c == ')' => c.len_utf8(),
                _ => return None,
            }
        };
    }
}

fn stands_alone(source: &str) -> bool {
    let mut compiler = compiler();
    // A line in a rule could otherwise pass for the start of a group.
    !source.contains(hu_scan_worker::engine::GROUP) && compiler.add_source(source).is_ok()
}

fn wanted(
    name: &str,
    meta: &[yara_x_parser::ast::Meta<'_>],
    source: &Source,
) -> Result<(), &'static str> {
    if source.leave_out.iter().any(|start| name.starts_with(start)) {
        return Err("kind we don't use");
    }
    if let Some(licence) = &source.only_with_licence {
        let has = meta.iter().any(|m| {
            m.identifier.name == "license"
                && matches!(&m.value, MetaValue::String((text, _)) if text == licence)
        });
        if !has {
            return Err("no clear licence");
        }
    }
    if let Some(min) = source.min_score {
        let score = meta.iter().find_map(|m| match (m.identifier.name, &m.value) {
            ("score", MetaValue::Integer((score, _))) => Some(*score),
            _ => None,
        });
        if score.is_some_and(|score| score < min) {
            return Err("score too low");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(min_score: Option<i64>, licence: Option<&str>) -> Source {
        Source {
            name: "x".into(),
            licence: String::new(),
            folder: None,
            url: None,
            commit: None,
            licence_file: None,
            yara: Vec::new(),
            hashes: Vec::new(),
            only_with_licence: licence.map(str::to_owned),
            min_score,
            leave_out: vec!["SUSP_".into()],
        }
    }

    const FILE: &str = r#"
import "pe"
rule good : tag { meta: license = "open" score = 80 condition: (pe.is_pe and (filesize > 1)) /* } */ // }
}
rule SUSP_hint { condition: true }
rule weak { meta: license = "open" score = 40 condition: true }
rule closed { meta: license = "not for business" condition: true }
private rule hidden { meta: license = "open" condition: true }
rule needs { meta: license = "open" condition: good }
rule named { meta: license = "open" condition: filename == "a" }
rule known { meta: license = "open" condition: false }
rule good { meta: license = "open" condition: false }
"#;

    #[test]
    fn takes_only_rules_that_may_be_shared_and_work_alone() {
        let (mut group, mut out) = (Group::default(), LeftOut::default());
        let skip = BTreeSet::from(["x/known".to_owned()]);
        group.add(FILE, &source(Some(75), Some("open")), &skip, &mut out);
        assert_eq!(group.names, BTreeSet::from(["good".to_owned()]));
        assert_eq!(out.0.values().sum::<usize>(), 8, "{out:?}");
        assert_eq!(out.0["no clear licence"], 1);
        assert_eq!(out.0["score too low"], 1);
        assert!(stands_alone(&group.source()));
    }
}

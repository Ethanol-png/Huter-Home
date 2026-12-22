use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/copy.rs"));
}

/// The language every text must exist in. Others fall back to it.
const BASE_LANGUAGE: &str = "en";

/// Points at an entry in `docs/copy`, with the values to fill in.
///
/// Findings carry this instead of finished sentences, so the same finding can
/// be shown in any language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct TextRef {
    pub id: String,
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

impl TextRef {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), params: BTreeMap::new() }
    }

    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(name.into(), value.into());
        self
    }
}

impl From<&str> for TextRef {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

/// The words for one finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct PlainWords {
    pub title: String,
    /// The check's own name for lists, whatever the outcome, such as
    /// "Real-time antivirus". Lists use the title if this is left out.
    #[serde(default)]
    pub label: Option<String>,
    /// The outcome in a few words, shown under the label, such as
    /// "Microsoft Defender, on".
    #[serde(default)]
    pub short: Option<String>,
    /// "What this means".
    pub means: String,
    /// "What we'll do". Only left out when there is nothing to do.
    #[serde(default)]
    pub will_do: Option<String>,
    /// What the button says. It names the action, such as "Turn on".
    #[serde(default)]
    pub button: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    #[error("{file}: {source}")]
    Parse { file: String, source: Box<toml::de::Error> },
    #[error("{id} is defined twice, the second time in {file}")]
    Duplicate { id: String, file: String },
    #[error("there is no text for the language {0}")]
    UnknownLanguage(String),
}

/// All the plain-words text for one language, built into the program from
/// `docs/copy/<language>/*.toml`.
#[derive(Debug, Clone)]
pub struct Catalog {
    entries: BTreeMap<String, PlainWords>,
}

impl Catalog {
    /// Loads a language. Texts it doesn't have yet are shown in English.
    pub fn load(language: &str) -> Result<Self, CopyError> {
        let mut entries = load_language(BASE_LANGUAGE)?;
        if language != BASE_LANGUAGE {
            entries.extend(load_language(language)?);
        }
        Ok(Self { entries })
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// Finds the words and fills in the values. A missing entry is shown by its
    /// id, so a slip in the copy can't hide a finding.
    pub fn words(&self, text: &TextRef) -> PlainWords {
        let Some(entry) = self.entries.get(&text.id) else {
            return PlainWords {
                title: text.id.clone(),
                label: None,
                short: None,
                means: "Hüter found this but has no description for it yet.".to_owned(),
                will_do: None,
                button: None,
            };
        };
        let fill = |s: &String| fill(s, &text.params);
        PlainWords {
            title: fill(&entry.title),
            label: entry.label.as_ref().map(fill),
            short: entry.short.as_ref().map(fill),
            means: fill(&entry.means),
            will_do: entry.will_do.as_ref().map(fill),
            button: entry.button.as_ref().map(fill),
        }
    }
}

fn load_language(language: &str) -> Result<BTreeMap<String, PlainWords>, CopyError> {
    let mut entries = BTreeMap::new();
    let mut found = false;
    for (_, file, content) in embedded::COPY.iter().filter(|(lang, _, _)| *lang == language) {
        found = true;
        let parsed: BTreeMap<String, PlainWords> = toml::from_str(content).map_err(|source| {
            CopyError::Parse { file: (*file).to_owned(), source: Box::new(source) }
        })?;
        for (id, words) in parsed {
            if entries.contains_key(&id) {
                return Err(CopyError::Duplicate { id, file: (*file).to_owned() });
            }
            entries.insert(id, words);
        }
    }
    if found { Ok(entries) } else { Err(CopyError::UnknownLanguage(language.to_owned())) }
}

/// Replaces `{name}` in one pass, so a value that itself contains braces is
/// shown as it is.
fn fill(template: &str, params: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}').and_then(|end| Some((params.get(&after[..end])?, end))) {
            Some((value, end)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words that scare people without telling them anything.
    const ALARMIST: [&str; 6] = ["critical", "at risk", "danger!", "immediately", "hacked!", "!!"];

    fn languages() -> Vec<&'static str> {
        let mut all: Vec<_> = embedded::COPY.iter().map(|(lang, _, _)| *lang).collect();
        all.dedup();
        all
    }

    #[test]
    fn every_text_is_complete_and_calm() {
        for language in languages() {
            for (id, words) in load_language(language).unwrap() {
                assert!(!words.title.trim().is_empty(), "{language}/{id}: no title");
                assert!(!words.means.trim().is_empty(), "{language}/{id}: no \"means\"");
                assert!(
                    words.button.is_none() || words.will_do.is_some(),
                    "{language}/{id}: a button needs \"will_do\" so people know what it does"
                );
                let all = format!(
                    "{} {} {}",
                    words.title,
                    words.means,
                    words.will_do.as_deref().unwrap_or_default()
                )
                .to_lowercase();
                for word in ALARMIST {
                    assert!(!all.contains(word), "{language}/{id}: says \"{word}\"");
                }
            }
        }
    }

    #[test]
    fn translations_only_use_ids_that_exist_in_english() {
        let english = load_language(BASE_LANGUAGE).unwrap();
        for language in languages() {
            for id in load_language(language).unwrap().keys() {
                assert!(english.contains_key(id), "{language}/{id} is not in English");
            }
        }
    }

    #[test]
    fn fills_in_values_once() {
        let params = BTreeMap::from([
            ("app".to_owned(), "{size}".to_owned()),
            ("size".to_owned(), "2 GB".to_owned()),
        ]);
        assert_eq!(fill("{app} uses {size}, {other} {", &params), "{size} uses 2 GB, {other} {");
    }

    #[test]
    fn a_missing_text_still_shows_the_finding() {
        let words = Catalog::load("en").unwrap().words(&TextRef::new("no.such.text"));
        assert_eq!(words.title, "no.such.text");
    }

    #[test]
    fn an_unknown_language_is_an_error() {
        assert!(matches!(Catalog::load("xx"), Err(CopyError::UnknownLanguage(_))));
    }
}

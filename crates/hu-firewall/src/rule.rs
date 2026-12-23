use std::collections::BTreeMap;
use std::net::IpAddr;

use hu_fix::Problem;
use hu_netscan::{Country, country};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Every rule of Hüter is in this group, in Windows' own list too. Plain
/// letters, because other tools show it.
pub const GROUP: &str = "Hueter Home";

/// Windows gets slow with very long lists in one rule.
const PER_RULE: usize = 1000;
/// More than any person types or any block list needs.
const MAX_ADDRESSES: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Verdict {
    Block,
    LetIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    In,
    Out,
}

/// One rule in Windows' firewall.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// `Hueter: <what> [<key>/<number>]`. The key says what the rule belongs to.
    pub name: String,
    pub description: String,
    pub verdict: Verdict,
    pub direction: Direction,
    /// The program it is about. Nothing for every program.
    pub app: Option<String>,
    /// Who is on the other side, in Windows' own notation. Empty for everybody.
    pub addresses: String,
    /// Only on private networks.
    pub private_only: bool,
}

/// What a rule is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Target {
    App {
        path: String,
    },
    Country {
        country: Country,
    },
    /// Single addresses, or `first-last`. `name` is for the person.
    Addresses {
        name: String,
        addresses: Vec<String>,
    },
}

impl Target {
    /// The same for the same target, so that asking twice makes one rule.
    pub(crate) fn key(&self, verdict: Verdict) -> String {
        let verdict = match verdict {
            Verdict::Block => "block",
            Verdict::LetIn => "let-in",
        };
        match self {
            // Windows doesn't tell upper and lower case apart in paths.
            Self::App { path } => format!("{verdict}-app-{}", short_hash(&path.to_lowercase())),
            Self::Country { country } => format!("{verdict}-country-{}", country.as_str()),
            Self::Addresses { name, .. } => format!("{verdict}-list-{}", short_hash(name)),
        }
    }

    /// What to call it in Windows' list.
    pub(crate) fn label(&self) -> String {
        match self {
            Self::App { path } => file_name(path).to_owned(),
            Self::Country { country } => country.as_str().to_owned(),
            Self::Addresses { name, .. } => name.clone(),
        }
    }

    /// Refuses what makes no sense, or would harm the PC.
    pub(crate) fn check(&self) -> Result<(), Problem> {
        match self {
            Self::App { path } => check_app(path),
            Self::Country { country } => {
                if country::all().contains(country) {
                    Ok(())
                } else {
                    Err(Problem::bad_request("this country isn't in the list"))
                }
            }
            Self::Addresses { name, addresses } => {
                if hu_netscan::plain(name).as_ref() != Some(name) || name.contains(['[', ']', '|'])
                {
                    return Err(Problem::bad_request("the list needs a plain name"));
                }
                if addresses.is_empty() || addresses.len() > MAX_ADDRESSES {
                    return Err(Problem::bad_request("the list is empty or too long"));
                }
                addresses.iter().try_for_each(|a| range(a).map(drop))
            }
        }
    }

    pub(crate) fn rules(&self, verdict: Verdict) -> Result<Vec<Rule>, Problem> {
        let key = self.key(verdict);
        let (app, lists) = match self {
            Self::App { path } => (Some(path.clone()), vec![String::new()]),
            Self::Country { country } => (None, lists(&country::blocks(*country))),
            Self::Addresses { addresses, .. } => {
                let ranges: Vec<_> =
                    addresses.iter().map(|a| range(a)).collect::<Result<_, _>>()?;
                (None, lists(&ranges))
            }
        };
        let directions: &[Direction] = match verdict {
            Verdict::Block => &[Direction::In, Direction::Out],
            Verdict::LetIn => &[Direction::In],
        };
        let description = match self {
            Self::App { path } => path.clone(),
            _ => self.label(),
        };
        let mut rules = Vec::new();
        for addresses in &lists {
            for &direction in directions {
                rules.push(Rule {
                    name: format!("Hueter: {} [{key}/{}]", self.label(), rules.len() + 1),
                    description: format!("Made by Hueter Home. {description}"),
                    verdict,
                    direction,
                    app: app.clone(),
                    addresses: addresses.clone(),
                    private_only: verdict == Verdict::LetIn,
                });
            }
        }
        Ok(rules)
    }
}

/// The key in a rule's name.
pub(crate) fn key_of(name: &str) -> Option<&str> {
    let (_, key) = name.strip_prefix("Hueter: ")?.strip_suffix(']')?.rsplit_once('[')?;
    let (key, number) = key.split_once('/')?;
    number.parse::<u32>().ok()?;
    key.split_once('-').map(|_| key)
}

fn short_hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The last part of a Windows path, on any system.
fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

fn check_app(path: &str) -> Result<(), Problem> {
    let refused = |why: &str| Err(Problem::bad_request(why));
    let bytes = path.as_bytes();
    let on_a_drive = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && &bytes[1..3] == br":\"
        && path.chars().count() <= 1024;
    // `|` separates the parts of a rule where Windows stores it.
    let odd = path.chars().any(|c| c.is_control() || r#"/"<>|?*%"#.contains(c));
    let parts: Vec<String> = path.split('\\').skip(1).map(str::to_lowercase).collect();
    // Windows ignores dots and spaces at the end of a name, and "a:b" is a
    // hidden part of a file. Both would hide which file is meant.
    let hidden = parts.iter().any(|p| p.is_empty() || p.ends_with(['.', ' ']) || p.contains(':'));
    if !on_a_drive || odd || hidden {
        return refused("this isn't the full path of a program");
    }
    if !parts.last().is_some_and(|file| file.ends_with(".exe") && file.len() > 4) {
        return refused("only programs can be blocked");
    }
    // Short names such as PROGRA~1 lead to the same places.
    if parts.iter().any(|p| p.contains('~')) {
        return refused("give the long name of the path");
    }
    let protected = parts[0] == "windows"
        || parts.iter().any(|p| {
            p.starts_with("windows defender")
                || p == "microsoft security client"
                || p == "hüter home"
                || p == "hueter home"
        });
    if protected {
        return refused("Windows, its protection and Hüter itself can't be blocked");
    }
    Ok(())
}

fn range(text: &str) -> Result<(IpAddr, IpAddr), Problem> {
    let bad = || Problem::bad_request(format!("{text:?} isn't an address"));
    let parse = |ip: &str| ip.trim().parse::<IpAddr>().map_err(|_| bad());
    let (first, last) = match text.split_once('-') {
        Some((first, last)) => (parse(first)?, parse(last)?),
        None => (parse(text)?, parse(text)?),
    };
    if first.is_ipv4() == last.is_ipv4() && first <= last { Ok((first, last)) } else { Err(bad()) }
}

fn lists(ranges: &[(IpAddr, IpAddr)]) -> Vec<String> {
    let text = |(first, last): &(IpAddr, IpAddr)| {
        if first == last { first.to_string() } else { format!("{first}-{last}") }
    };
    ranges
        .chunks(PER_RULE)
        .map(|some| some.iter().map(text).collect::<Vec<_>>().join(","))
        .collect()
}

/// Something Hüter blocks or lets in, for the list on the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct OwnRule {
    /// For [`crate::RemoveRule`].
    pub key: String,
    pub verdict: Verdict,
    /// The program's file name, the country's code or the list's name.
    pub label: String,
    /// The program, if it is about one.
    pub app: Option<String>,
    pub country: Option<Country>,
}

/// What Hüter's rules do, without how many rules that takes.
pub fn own_rules(rules: &[Rule]) -> Vec<OwnRule> {
    let mut own = BTreeMap::new();
    for rule in rules {
        let Some(key) = key_of(&rule.name) else { continue };
        own.entry(key.to_owned()).or_insert_with(|| {
            let label = rule.name.trim_start_matches("Hueter: ");
            OwnRule {
                key: key.to_owned(),
                verdict: rule.verdict,
                label: label.rsplit_once(" [").map_or(label, |(label, _)| label).to_owned(),
                app: rule.app.clone(),
                country: key.rsplit_once("-country-").and_then(|(_, code)| Country::new(code)),
            }
        });
    }
    own.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str) -> Target {
        Target::App { path: path.to_owned() }
    }

    #[test]
    fn an_app_gets_one_rule_each_way() {
        let game = app(r"C:\Games\Chess [2]\chess.exe");
        game.check().unwrap();
        let rules = game.rules(Verdict::Block).unwrap();
        assert_eq!(
            rules.iter().map(|r| r.direction).collect::<Vec<_>>(),
            [Direction::In, Direction::Out]
        );
        assert_eq!(key_of(&rules[1].name), Some(game.key(Verdict::Block).as_str()));
        assert_eq!(
            app(r"c:\games\chess [2]\CHESS.exe").key(Verdict::Block),
            game.key(Verdict::Block)
        );
        assert_ne!(game.key(Verdict::LetIn), game.key(Verdict::Block));
        let own = own_rules(&rules);
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].label.as_str(), &own[0].app), ("chess.exe", &rules[0].app));
    }

    #[test]
    fn windows_its_protection_and_odd_paths_are_refused() {
        for bad in [
            r"C:\Windows\System32\svchost.exe",
            r"c:\WINDOWS\explorer.exe",
            r"C:\ProgramData\Microsoft\Windows Defender\Platform\4.18\MsMpEng.exe",
            r"C:\Program Files\Windows Defender Advanced Threat Protection\MsSense.exe",
            r"C:\Program Files\Hüter Home\huter-home.exe",
            r"C:\Games\..\Windows\System32\svchost.exe",
            r"C:\Games\.\chess.exe",
            r"C:\WINDOW~1\System32\svchost.exe",
            r"C:\Windows.\System32\svchost.exe",
            r"C:\\Windows\System32\svchost.exe",
            r"C:/Windows/System32/svchost.exe",
            r"\\server\share\a.exe",
            r"\\?\C:\Windows\explorer.exe",
            r"C:\a.exe|Action=Allow|b.exe",
            r"C:\a.txt:b.exe",
            r"%windir%\explorer.exe",
            r"C:\notes.txt",
            r"C:\.exe",
            "chess.exe",
            "",
        ] {
            assert!(app(bad).check().is_err(), "{bad}");
        }
    }

    #[test]
    fn countries_and_lists_are_split_into_rules_of_a_sensible_size() {
        let us = Target::Country { country: Country::new("US").unwrap() };
        us.check().unwrap();
        let rules = us.rules(Verdict::Block).unwrap();
        assert!(rules.len() > 4);
        assert!(rules.iter().all(|r| r.addresses.split(',').count() <= PER_RULE));
        let own = own_rules(&rules);
        assert_eq!((own.len(), own[0].country), (1, Country::new("US")));

        let list = |addresses: &[&str]| Target::Addresses {
            name: "My list".to_owned(),
            addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
        };
        let good = list(&["192.0.2.1", "192.0.2.5-192.0.2.9", "2001:db8::1"]);
        good.check().unwrap();
        assert_eq!(
            good.rules(Verdict::Block).unwrap()[0].addresses,
            "192.0.2.1,192.0.2.5-192.0.2.9,2001:db8::1"
        );
        for bad in [&[][..], &["*"], &["192.0.2.9-192.0.2.5"], &["1.1.1.1-::1"], &["LocalSubnet"]] {
            assert!(list(bad).check().is_err(), "{bad:?}");
        }
        assert!(Target::Country { country: Country::new("ZZ").unwrap() }.check().is_err());
    }

    #[test]
    fn other_names_have_no_key() {
        for name in ["Core Networking [a/1]", "Hueter: x", "Hueter: x [a-b]", "Hueter: x [a-b/c]"] {
            assert_eq!(key_of(name), None, "{name}");
        }
    }
}

//! Takes the settings away again, and can put them back.
//!
//! Only the places that the check looks at can ever be written, whatever the
//! undo history says. Settings that a policy gives one user are left to the
//! person: Windows lets no ordinary program change those.

use std::fs;
use std::io;
use std::sync::Arc;

use hu_core::{ActionGroup, Needs, Risk, UndoSupport};
use hu_fix::{About, Action, Approval, Problem, Reach};
use hu_sysinfo::Hive;
use serde::{Deserialize, Serialize};

use crate::store::{Data, Store};
use crate::{CHROMIUM, FIREFOX, INTERNET, LISTS, SETTINGS, hosts};

/// One registry value that is in the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    pub key: String,
    pub name: String,
    pub data: Data,
}

/// One line of the hosts file, and where it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub at: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub values: Vec<Value>,
    pub lines: Vec<Line>,
}

/// The keys that hold policies for the whole PC, each with the one value to
/// take, or `None` for all of them.
fn policies() -> Vec<(String, Option<&'static str>)> {
    let mut places = Vec::new();
    for browser in CHROMIUM {
        places.extend(SETTINGS.iter().map(|(name, _)| (browser.policy.to_owned(), Some(*name))));
        places.extend(LISTS.iter().map(|(list, _)| (format!(r"{}\{list}", browser.policy), None)));
    }
    places.push((format!(r"{FIREFOX}\Homepage"), Some("URL")));
    places.push((format!(r"{FIREFOX}\Extensions\Install"), None));
    places
}

fn may_write(value: &Value) -> bool {
    policies().iter().any(|(key, name)| {
        key.eq_ignore_ascii_case(&value.key) && name.is_none_or(|name| name == value.name)
    })
}

/// Removes what a policy of the whole PC forces on the browsers, and the hosts
/// file's detours.
pub struct RemovePcHijacks(pub Arc<dyn Store>);

impl RemovePcHijacks {
    /// An employer's policies are theirs to change, not Hüter's.
    fn is_managed(&self) -> Result<bool, Problem> {
        let key = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters";
        let values = self.0.values(Hive::LocalMachine, key)?;
        Ok(values.iter().any(|(name, data)| {
            name.eq_ignore_ascii_case("Domain") && matches!(data, Data::Text(t) if !t.is_empty())
        }))
    }

    fn file(&self) -> Result<Vec<u8>, Problem> {
        match fs::read(self.0.hosts()?) {
            Ok(content) => Ok(content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(Problem::failed(error)),
        }
    }

    fn write(&self, lines: &[&[u8]]) -> Result<(), Problem> {
        fs::write(self.0.hosts()?, lines.concat()).map_err(Problem::failed)
    }
}

impl Action for RemovePcHijacks {
    const NAME: &'static str = "hijack.remove-pc";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = State;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About {
            group: ActionGroup::Settings,
            risk: Risk::Medium,
            undo: UndoSupport::Full,
            needs: Needs::default(),
            // A policy can also force something protective, so no program may
            // have it removed without Windows asking.
            approval: Approval::Always,
            done: "scan.hijack.done.pc".into(),
        })
    }

    fn read(&self, (): &()) -> Result<State, Problem> {
        let mut values = Vec::new();
        for (key, only) in policies() {
            for (name, data) in self.0.values(Hive::LocalMachine, &key)? {
                if only.is_none_or(|only| only == name) {
                    values.push(Value { key: key.clone(), name, data });
                }
            }
        }
        let content = self.file()?;
        let mut lines = Vec::new();
        for (at, line) in content.split_inclusive(|byte| *byte == b'\n').enumerate() {
            if !hosts::lines(&String::from_utf8_lossy(line)).is_empty() {
                // Put back byte for byte, or not touched at all.
                let text = String::from_utf8(line.to_vec())
                    .map_err(|_| Problem::failed("a line of the hosts file can't be read"))?;
                lines.push(Line { at, text });
            }
        }
        Ok(State { values, lines })
    }

    fn is_done(&self, (): &(), now: &State) -> bool {
        now.values.is_empty() && now.lines.is_empty()
    }

    fn apply(&self, (): &(), before: &State) -> Result<(), Problem> {
        if !before.values.is_empty() && self.is_managed()? {
            return Err(Problem::Managed);
        }
        for value in before.values.iter().filter(|value| may_write(value)) {
            self.0.set(Hive::LocalMachine, &value.key, &value.name, None)?;
        }
        if before.lines.is_empty() {
            return Ok(());
        }
        let content = self.file()?;
        let kept: Vec<&[u8]> = content
            .split_inclusive(|byte| *byte == b'\n')
            .filter(|line| !before.lines.iter().any(|gone| gone.text.as_bytes() == *line))
            .collect();
        self.write(&kept)
    }

    fn restore(&self, (): &(), before: &State) -> Result<(), Problem> {
        for value in before.values.iter().filter(|value| may_write(value)) {
            self.0.set(Hive::LocalMachine, &value.key, &value.name, Some(&value.data))?;
        }
        if before.lines.is_empty() {
            return Ok(());
        }
        let content = self.file()?;
        let mut lines: Vec<&[u8]> = content.split_inclusive(|byte| *byte == b'\n').collect();
        for gone in &before.lines {
            let text = gone.text.as_bytes();
            // Only what the check would take out again can be put in.
            if hosts::lines(&gone.text).is_empty() || lines.contains(&text) {
                continue;
            }
            let at = gone.at.min(lines.len());
            // The line before must end, or the two would run together.
            if at > 0 && !lines[at - 1].ends_with(b"\n") {
                lines.insert(at, b"\r\n");
                lines.insert(at + 1, text);
            } else {
                lines.insert(at, text);
            }
        }
        self.write(&lines)
    }
}

/// Switches off the signed-in user's proxy and proxy script.
pub struct TurnOffProxy(pub Arc<dyn Store>);

impl Action for TurnOffProxy {
    const NAME: &'static str = "hijack.turn-off-proxy";
    const REACH: Reach = Reach::User;
    type Params = ();
    type State = State;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About {
            group: ActionGroup::Settings,
            risk: Risk::Medium,
            undo: UndoSupport::Full,
            needs: Needs::default(),
            approval: Approval::Never,
            done: "scan.hijack.done.proxy".into(),
        })
    }

    fn read(&self, (): &()) -> Result<State, Problem> {
        let values = self.0.values(Hive::CurrentUser, INTERNET)?;
        let values = values
            .into_iter()
            .filter(|(name, data)| match name.as_str() {
                "ProxyEnable" => *data == Data::Number(1),
                "AutoConfigURL" => matches!(data, Data::Text(text) if !text.trim().is_empty()),
                _ => false,
            })
            .map(|(name, data)| Value { key: INTERNET.to_owned(), name, data })
            .collect();
        Ok(State { values, lines: Vec::new() })
    }

    fn is_done(&self, (): &(), now: &State) -> bool {
        now.values.is_empty()
    }

    fn apply(&self, (): &(), before: &State) -> Result<(), Problem> {
        for value in &before.values {
            // The proxy's address stays, so that switching it back on works.
            let off = (value.name == "ProxyEnable").then_some(Data::Number(0));
            if value.name == "ProxyEnable" || value.name == "AutoConfigURL" {
                self.0.set(Hive::CurrentUser, INTERNET, &value.name, off.as_ref())?;
            }
        }
        Ok(())
    }

    fn restore(&self, (): &(), before: &State) -> Result<(), Problem> {
        for value in &before.values {
            if value.name == "ProxyEnable" || value.name == "AutoConfigURL" {
                self.0.set(Hive::CurrentUser, INTERNET, &value.name, Some(&value.data))?;
            }
        }
        Ok(())
    }
}

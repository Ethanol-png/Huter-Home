//! What is new since the last look, and which of it interrupts the person.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use hu_core::TextRef;
use hu_scan::places::program_in;
use hu_sysinfo::startup::{Item, readable_name};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::look::{FailedSignIn, Look, Running, Stick};
use crate::senses::{Sense, Use};
use crate::settings::Baseline;
use crate::signature::Signature;
use crate::tools::{Tool, ToolKind};

/// One pop-up a day at most, unless something is urgent.
const BUDGET: Duration = Duration::days(1);
/// The same urgent thing isn't reported twice within this time.
const REPEAT: Duration = Duration::days(1);

/// This many failed sign-ins within [`ATTACK_TIME`] are no typing mistakes.
const ATTACK: usize = 10;
const ATTACK_TIME: Duration = Duration::minutes(10);

/// A program that keeps this share of the whole processor busy…
const BUSY_SHARE: f64 = 0.4;
/// …for this long may be mining coins for someone else.
const BUSY_TIME: Duration = Duration::minutes(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "watch/"))]
pub enum Level {
    /// Goes into the timeline only.
    Record,
    /// Worth a look.
    Notice,
    /// Needs the person now.
    Urgent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// What it is about, such as `tool:AnyDesk`. "Don't tell me again" works
    /// by this.
    pub about: String,
    pub level: Level,
    pub text: TextRef,
    /// Whether to show a pop-up. The rest waits in the app.
    pub pop_up: bool,
}

/// What the watcher remembers between looks and between starts of the app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    // `None` until the first look that could read it. What is there on that
    // look is the person's normal, and no news.
    startup: Option<BTreeMap<String, String>>,
    admins: Option<BTreeSet<String>>,
    tools: Option<BTreeSet<Tool>>,
    uses: Option<BTreeMap<String, i64>>,
    sticks: Option<BTreeSet<String>>,
    muted: BTreeSet<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    last_notice: Option<OffsetDateTime>,
    /// Seconds since 1970 of the last alert about each urgent thing.
    urgent: BTreeMap<String, i64>,
    /// The protections as they were last seen.
    pub(crate) settings: Option<Baseline>,
}

#[derive(Default)]
pub struct Watcher {
    pub memory: Memory,
    /// A game, a full screen or a presentation is running.
    quiet: bool,
    busy: HashMap<i64, Busy>,
    last_look: Option<OffsetDateTime>,
    pub(crate) settings_looked: Option<OffsetDateTime>,
    /// Protections that looked switched off once, and since when.
    pub(crate) pending: BTreeMap<String, OffsetDateTime>,
}

struct Busy {
    path: String,
    used: i64,
    /// Since when it has been busy without a break.
    since: Option<OffsetDateTime>,
    reported: bool,
}

/// What the watcher needs to know about the PC to judge what it sees.
pub struct Judge<'a> {
    pub is_file: &'a dyn Fn(&Path) -> bool,
    pub signature: &'a dyn Fn(&Path) -> Signature,
    /// Processor cores.
    pub cores: usize,
}

impl Watcher {
    pub fn new(memory: Memory) -> Self {
        Self { memory, ..Self::default() }
    }

    /// While `quiet`, only urgent things pop up. The rest goes to the timeline
    /// and leaves the day's pop-up for later.
    pub fn set_quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
    }

    /// What is new since the last look, the most important first.
    pub fn compare(&mut self, look: &Look, judge: &Judge<'_>, now: OffsetDateTime) -> Vec<Event> {
        let mut news = Vec::new();
        if let Ok(startup) = &look.startup {
            self.startup(&startup.items, judge, &mut news);
        }
        if let Ok(admins) = &look.admins {
            let text = |name: &String| TextRef::new("watch.admin.new").with("account", name);
            let new = added(&mut self.memory.admins, admins);
            news.extend(new.iter().map(|n| (format!("admin:{n}"), Level::Urgent, text(n))));
        }
        if let Ok(tools) = &look.tools {
            for Tool { kind, name } in added(&mut self.memory.tools, tools) {
                let text = match kind {
                    ToolKind::Remote => "watch.remote-tool.new",
                    ToolKind::Spying => "watch.spying-tool.new",
                };
                let text = TextRef::new(text).with("tool", &name);
                news.push((format!("tool:{name}"), Level::Urgent, text));
            }
        }
        if let Ok(uses) = &look.uses {
            self.uses(uses, &mut news);
        }
        if let Ok(sticks) = &look.sticks {
            self.sticks(sticks, &mut news);
        }
        if let Ok(failed) = &look.failed_sign_ins {
            news.extend(attack(failed, now));
        }
        if let Ok(programs) = &look.programs {
            self.busy(programs, judge, now, &mut news);
        }
        self.last_look = Some(now);
        news.sort_by_key(|(_, level, _)| std::cmp::Reverse(*level));
        news.into_iter()
            .filter_map(|(about, level, text)| self.event(about, level, text, now))
            .collect()
    }

    /// Makes an event of something the app found out by itself, such as a
    /// harmful download. `None` if the person has just been told.
    pub fn event(
        &mut self,
        about: String,
        level: Level,
        text: TextRef,
        now: OffsetDateTime,
    ) -> Option<Event> {
        let level = if self.memory.muted.contains(&about) { Level::Record } else { level };
        // A clock that was set back must not silence alerts.
        let recent = |then: OffsetDateTime, time| (Duration::ZERO..time).contains(&(now - then));
        let pop_up = match level {
            Level::Record => false,
            Level::Notice => {
                let free = !self.quiet
                    && !self.memory.last_notice.is_some_and(|last| recent(last, BUDGET));
                if free {
                    self.memory.last_notice = Some(now);
                }
                free
            }
            Level::Urgent => {
                let last = self.memory.urgent.get(&about);
                let last = last.and_then(|at| OffsetDateTime::from_unix_timestamp(*at).ok());
                if last.is_some_and(|last| recent(last, REPEAT)) {
                    return None;
                }
                self.memory.urgent.insert(about.clone(), now.unix_timestamp());
                true
            }
        };
        Some(Event { at: now, about, level, text, pop_up })
    }

    /// "Don't tell me about this again."
    pub fn mute(&mut self, about: &str) {
        self.memory.muted.insert(about.to_owned());
    }

    pub fn unmute_all(&mut self) {
        self.memory.muted.clear();
    }

    pub fn muted(&self) -> usize {
        self.memory.muted.len()
    }

    fn startup(&mut self, items: &[Item], judge: &Judge<'_>, news: &mut Vec<News>) {
        let key = |item: &Item| format!("startup:{:?}:{}", item.source, item.name);
        let now = items.iter().map(|item| (key(item), item.command.clone())).collect();
        let Some(before) = self.memory.startup.replace(now) else { return };
        for item in items {
            let about = key(item);
            let (level, text) = match before.get(&about) {
                Some(command) if *command == item.command => continue,
                // Mostly an app that updated itself.
                Some(_) => (Level::Record, "watch.startup.changed"),
                None if is_ordinary(&item.command, judge) => (Level::Record, "watch.startup.new"),
                None => (Level::Notice, "watch.startup.new"),
            };
            let name = item.name.rsplit('\\').next().unwrap_or(&item.name);
            let text =
                TextRef::new(text).with("app", readable_name(name)).with("program", &item.command);
            news.push((about, level, text));
        }
    }

    fn uses(&mut self, uses: &[Use], news: &mut Vec<News>) {
        let key = |used: &Use| format!("{:?}:{}", used.sense, used.id).to_lowercase();
        let now = uses.iter().map(|used| (key(used), used.from.unix_timestamp())).collect();
        let Some(before) = self.memory.uses.replace(now) else { return };
        for used in uses {
            let about = key(used);
            let last = before.get(&about);
            if last.is_some_and(|last| used.from.unix_timestamp() <= *last) {
                continue;
            }
            let text = match (used.sense, last) {
                (Sense::Camera, None) => "watch.camera.new",
                (Sense::Camera, Some(_)) => "watch.camera.used",
                (Sense::Microphone, None) => "watch.microphone.new",
                (Sense::Microphone, Some(_)) => "watch.microphone.used",
            };
            let level = if last.is_none() { Level::Notice } else { Level::Record };
            news.push((about, level, TextRef::new(text).with("app", &used.app)));
        }
    }

    fn sticks(&mut self, sticks: &[Stick], news: &mut Vec<News>) {
        // Sticks stay known after they are pulled out.
        let first = self.memory.sticks.is_none();
        let known = self.memory.sticks.get_or_insert_default();
        for stick in sticks {
            if known.insert(stick.serial.clone()) && !first {
                let name = if stick.label.is_empty() { &stick.drive } else { &stick.label };
                let text =
                    TextRef::new("watch.stick.new").with("name", name).with("drive", &stick.drive);
                news.push((format!("stick:{}", stick.serial), Level::Notice, text));
            }
        }
    }

    fn busy(
        &mut self,
        programs: &[Running],
        judge: &Judge<'_>,
        now: OffsetDateTime,
        news: &mut Vec<News>,
    ) {
        let passed = self.last_look.map(|last| (now - last).as_seconds_f64()).unwrap_or_default();
        let mut before = std::mem::take(&mut self.busy);
        for program in programs {
            // Windows gives a program's number away again after it ends.
            let last = before
                .remove(&program.id)
                .filter(|last| last.path == program.path && last.used <= program.used);
            let mut busy = Busy {
                path: program.path.clone(),
                used: program.used,
                since: None,
                reported: last.as_ref().is_some_and(|last| last.reported),
            };
            if let (Some(last), true) = (last, passed > 0.0) {
                let seconds = (program.used - last.used) as f64 / 1e7;
                if seconds / passed / judge.cores.max(1) as f64 >= BUSY_SHARE {
                    busy.since = last.since.or(self.last_look);
                }
            }
            if !busy.reported && busy.since.is_some_and(|since| now - since >= BUSY_TIME) {
                busy.reported = true;
                let path = Path::new(&program.path);
                // Games and video editors are busy too, but they are signed.
                if (judge.signature)(path) == Signature::Missing {
                    let name = program.path.rsplit('\\').next().unwrap_or(&program.path);
                    let text =
                        TextRef::new("watch.busy").with("app", name).with("program", &program.path);
                    news.push((format!("busy:{}", program.path), Level::Notice, text));
                }
            }
            self.busy.insert(program.id, busy);
        }
    }
}

type News = (String, Level, TextRef);

/// What is in `now` but not in `memory`, which then holds `now`.
fn added<T: Ord + Clone>(memory: &mut Option<BTreeSet<T>>, now: &BTreeSet<T>) -> Vec<T> {
    match memory.replace(now.clone()) {
        None => Vec::new(),
        Some(before) => now.difference(&before).cloned().collect(),
    }
}

/// Whether a startup item starts a program whose maker signed it, and which
/// does only its own work. Windows' script programs run whatever they are told.
fn is_ordinary(command: &str, judge: &Judge<'_>) -> bool {
    const RUN_ANYTHING: [&str; 10] = [
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "wscript.exe",
        "cscript.exe",
        "mshta.exe",
        "rundll32.exe",
        "regsvr32.exe",
        "msiexec.exe",
        "conhost.exe",
    ];
    let Some(program) = program_in(command, judge.is_file) else { return false };
    let text = program.to_string_lossy();
    let name = text.rsplit(['\\', '/']).next().unwrap_or_default();
    !RUN_ANYTHING.iter().any(|run| name.eq_ignore_ascii_case(run))
        && (judge.signature)(&program) == Signature::Valid
}

/// Many failed sign-ins from outside within a short time.
fn attack(failed: &[FailedSignIn], now: OffsetDateTime) -> Option<News> {
    let recent: Vec<_> = failed.iter().filter(|f| (now - f.at).abs() <= ATTACK_TIME).collect();
    let mut by_address = BTreeMap::<&str, usize>::new();
    for failed in &recent {
        *by_address.entry(&failed.address).or_default() += 1;
    }
    let (address, _) = by_address.into_iter().max_by_key(|(_, count)| *count)?;
    (recent.len() >= ATTACK).then(|| {
        let text = TextRef::new("watch.sign-ins.failed")
            .with("count", recent.len().to_string())
            .with("address", address);
        ("sign-ins".to_owned(), Level::Urgent, text)
    })
}

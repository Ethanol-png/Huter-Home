//! Temporary files and browser data, by the same allow-list as the junk
//! cleaner, moved to the same holding area.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::SystemTime;

use hu_cleaner::junk::{self, Group, Line, Preview};
use hu_cleaner::rules::Rule;
use hu_cleaner::{Guard, HoldingArea};
use hu_core::{ActionGroup, Fix, Needs, Risk, TextRef, UndoSupport};

use crate::{Choice, Ctx, Done, Item, Step, StepId};

pub struct Junk {
    id: StepId,
    rules: Vec<Rule>,
    guard: Arc<Guard>,
    holding: Arc<HoldingArea>,
    now: fn() -> SystemTime,
    seen: Option<Preview>,
}

impl Junk {
    /// The junk step and the browser data step, from one list of rules. Rules
    /// that need administrator rights are left out. `now` is
    /// [`SystemTime::now`], except in tests.
    pub fn split(
        rules: Vec<Rule>,
        guard: Arc<Guard>,
        holding: Arc<HoldingArea>,
        now: fn() -> SystemTime,
    ) -> [Self; 2] {
        let (browser, other): (Vec<_>, Vec<_>) = rules
            .into_iter()
            .filter(|rule| !rule.needs_admin)
            .partition(|rule| rule.browser.is_some());
        [(StepId::Junk, other), (StepId::BrowserData, browser)].map(|(id, rules)| Self {
            id,
            rules,
            guard: Arc::clone(&guard),
            holding: Arc::clone(&holding),
            now,
            seen: None,
        })
    }

    fn prefix(&self) -> &'static str {
        match self.id {
            StepId::BrowserData => "browser/",
            _ => "junk/",
        }
    }

    fn item(&self, group: &Group) -> Item {
        let browser = group.browser.is_some();
        let fix = Fix::new(
            if browser { "fix.deep.browser-data" } else { "fix.deep.junk" },
            ActionGroup::Cleanup,
            if group.pre_ticked { Risk::Low } else { Risk::Medium },
            UndoSupport::Limited,
        )
        .needing(Needs { apps_closed: browser, ..Needs::default() });
        let mut item = Item::new(
            format!("{}{}", self.prefix(), group.key),
            self.id,
            fix,
            TextRef::new(format!("clean.rule.{}", group.rule)),
        )
        .blocked_by(group.blocked.clone());
        item.browser = group.browser.clone();
        item.count = group.items;
        item.bytes = group.bytes;
        item
    }

    /// Every file of one item, to tell saved files apart from new ones.
    fn all_lines(&self, key: &str) -> Vec<Line> {
        self.files(key, 0, usize::MAX)
    }
}

impl Step for Junk {
    fn id(&self) -> StepId {
        self.id
    }

    fn find(&mut self, ctx: &Ctx<'_>) -> Result<Vec<Item>, String> {
        let preview = ctx.with_control(|control| {
            junk::preview(self.rules.clone(), &self.guard, control, (self.now)())
        });
        let items = preview.groups().iter().map(|group| self.item(group)).collect();
        self.seen = Some(preview);
        Ok(items)
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let preview = self.seen.as_ref().ok_or("Look for files first.")?;
        let choices: Vec<junk::Choice> = chosen
            .iter()
            .filter_map(|choice| {
                Some(junk::Choice {
                    group: choice.key.strip_prefix(self.prefix())?.to_owned(),
                    ticked: choice.ticked,
                    differing: choice.differing.clone(),
                })
            })
            .collect();
        let ids = preview.chosen(&choices);
        let cleaned = ctx
            .with_control(|control| {
                junk::apply(preview, &ids, &self.guard, &self.holding, control, (self.now)())
            })
            .map_err(|error| format!("Hüter couldn't make a place to keep the files: {error}"))?;
        Ok(Done {
            count: cleaned.moved.files,
            bytes: cleaned.moved.bytes,
            left_alone: cleaned.moved.skipped.len() as u64,
            batch: cleaned.moved.batch,
            changes: Vec::new(),
        })
    }

    fn files(&self, key: &str, from: usize, count: usize) -> Vec<Line> {
        let group = key.strip_prefix(self.prefix());
        match (&self.seen, group) {
            (Some(preview), Some(group)) => preview.page(group, from, count),
            _ => Vec::new(),
        }
    }

    fn paths(&self, key: &str, ids: &BTreeSet<u32>) -> Vec<String> {
        if ids.is_empty() {
            return Vec::new();
        }
        self.all_lines(key)
            .into_iter()
            .filter(|line| ids.contains(&line.id))
            .flat_map(|line| line.paths)
            .collect()
    }

    fn ids(&self, key: &str, paths: &[String]) -> BTreeSet<u32> {
        if paths.is_empty() {
            return BTreeSet::new();
        }
        let paths: HashSet<&str> = paths.iter().map(String::as_str).collect();
        self.all_lines(key)
            .into_iter()
            .filter(|line| line.paths.iter().any(|path| paths.contains(path.as_str())))
            .map(|line| line.id)
            .collect()
    }
}

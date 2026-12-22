//! Start-up items Windows has measured as slow. Never ticked for the person.

use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoSupport};
use hu_sysinfo::startup::{Source, Startup, readable_name};

use crate::{Choice, Ctx, Done, Item, Step, StepId};

type List = Box<dyn Fn() -> Result<Startup, String> + Send>;
/// Switches one item off, after writing down how to undo it, and returns the
/// id of that line.
type SwitchOff = Box<dyn FnMut(Source, &str) -> Result<String, String> + Send>;

pub struct Startups {
    list: List,
    switch_off: SwitchOff,
    /// Key, source and name of what was offered.
    offered: Vec<(String, Source, String)>,
}

impl Startups {
    pub fn new(list: List, switch_off: SwitchOff) -> Self {
        Self { list, switch_off, offered: Vec::new() }
    }
}

impl Step for Startups {
    fn id(&self) -> StepId {
        StepId::Startup
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        let startup = (self.list)()?;
        let slow = startup
            .items
            .iter()
            .filter(|item| item.enabled && !item.needs_admin && item.slowed_by_ms.is_some());
        Ok(slow
            .map(|found| {
                let key = format!("startup/{:?}/{}", found.source, found.name);
                self.offered.push((key.clone(), found.source, found.name.clone()));
                let fix = Fix::new(
                    "fix.startup.switch-off",
                    ActionGroup::StartupAndApps,
                    Risk::Medium,
                    UndoSupport::Full,
                );
                let mut item =
                    Item::new(key, StepId::Startup, fix, TextRef::new("deep.startup-slow"));
                item.subject = Some(readable_name(&found.name).to_owned());
                item.count = 1;
                item
            })
            .collect())
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let mut done = Done::default();
        let wanted: Vec<_> = self
            .offered
            .iter()
            .filter(|(key, ..)| chosen.iter().any(|choice| choice.ticked && choice.key == *key))
            .collect();
        for (number, (_, source, name)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, Some(wanted.len() as u64));
            match (self.switch_off)(*source, name) {
                Ok(change) => {
                    done.count += 1;
                    done.changes.push(change);
                }
                Err(_) => done.left_alone += 1,
            }
        }
        ctx.report(done.count + done.left_alone, Some(wanted.len() as u64));
        Ok(done)
    }
}

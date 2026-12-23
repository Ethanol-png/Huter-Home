//! Updates and drivers that Windows Update offers. There is no way back from
//! one, so what starts out ticked is up to the app: never a driver.

use hu_core::{Fix, TextRef};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// One update Windows Update offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemUpdate {
    /// Windows Update's id.
    pub id: String,
    pub title: String,
    /// The most it may download.
    pub bytes: u64,
    pub ticked: bool,
    /// The offer of the update, as the action describes itself.
    pub fix: Fix,
}

/// How an installation that worked ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installed {
    Now,
    /// A restart finishes it.
    AfterRestart,
}

type List = Box<dyn FnMut() -> Result<Vec<SystemUpdate>, String> + Send>;
/// Installs one update. The error is for the person.
type Install = Box<dyn FnMut(&SystemUpdate) -> Result<Installed, String> + Send>;

pub struct SystemUpdates {
    /// [`StepId::WindowsUpdates`] or [`StepId::Drivers`].
    id: StepId,
    list: List,
    install: Install,
    offered: Vec<(String, SystemUpdate)>,
}

impl SystemUpdates {
    pub fn new(id: StepId, list: List, install: Install) -> Self {
        Self { id, list, install, offered: Vec::new() }
    }
}

fn words(step: StepId, update: &SystemUpdate) -> TextRef {
    let id = if step == StepId::Drivers { "deep.driver-update" } else { "deep.windows-update" };
    TextRef::new(id).with("update", &update.title)
}

impl Step for SystemUpdates {
    fn id(&self) -> StepId {
        self.id
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        let step = self.id;
        let kind = if step == StepId::Drivers { "driver" } else { "windows-update" };
        Ok((self.list)()?
            .into_iter()
            .map(|update| {
                let key = format!("{kind}/{}", update.id);
                let mut item =
                    Item::new(key.clone(), step, update.fix.clone(), words(step, &update));
                item.count = 1;
                item.bytes = update.bytes;
                item.ticked = update.ticked;
                self.offered.push((key, update));
                item
            })
            .collect())
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let mut done = Done::default();
        let wanted: Vec<_> = self
            .offered
            .iter()
            .filter(|(key, _)| chosen.iter().any(|choice| choice.ticked && choice.key == *key))
            .collect();
        let total = Some(wanted.len() as u64);
        let step = self.id;
        for (number, (_, update)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, total);
            match (self.install)(update) {
                Ok(ended) => {
                    done.count += 1;
                    if ended == Installed::AfterRestart {
                        done.after_restart.push(words(step, update));
                    }
                }
                Err(reason) => done.failed.push(Failed { text: words(step, update), reason }),
            }
        }
        ctx.report(done.count + done.failed.len() as u64, total);
        Ok(done)
    }
}

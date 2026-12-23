//! Updates Windows itself offers. There is no way back from one. Only those
//! that Windows would install by itself start out ticked.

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
    list: List,
    install: Install,
    offered: Vec<(String, SystemUpdate)>,
}

impl SystemUpdates {
    pub fn new(list: List, install: Install) -> Self {
        Self { list, install, offered: Vec::new() }
    }
}

fn words(update: &SystemUpdate) -> TextRef {
    TextRef::new("deep.windows-update").with("update", &update.title)
}

impl Step for SystemUpdates {
    fn id(&self) -> StepId {
        StepId::WindowsUpdates
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        Ok((self.list)()?
            .into_iter()
            .map(|update| {
                let key = format!("windows-update/{}", update.id);
                let mut item = Item::new(
                    key.clone(),
                    StepId::WindowsUpdates,
                    update.fix.clone(),
                    words(&update),
                );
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
        for (number, (_, update)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, total);
            match (self.install)(update) {
                Ok(ended) => {
                    done.count += 1;
                    if ended == Installed::AfterRestart {
                        done.after_restart.push(words(update));
                    }
                }
                Err(reason) => done.failed.push(Failed { text: words(update), reason }),
            }
        }
        ctx.report(done.count + done.failed.len() as u64, total);
        Ok(done)
    }
}

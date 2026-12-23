//! Tasks Windows' own tools do for the whole PC, such as a restore point or a
//! drive optimisation. None of them can be taken back.

use hu_core::{Fix, TextRef};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// One task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chore {
    /// Unique among all items, such as `upkeep/drives`.
    pub key: String,
    pub text: TextRef,
    /// The offer of the task, as the action describes itself.
    pub fix: Fix,
    /// Whether it starts out ticked.
    pub ticked: bool,
}

/// What there is to say about a task that ran.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// Which words say what it found.
    pub found: Option<TextRef>,
    /// A restart of the PC finishes it.
    pub restart: bool,
}

type List = Box<dyn FnMut() -> Result<Vec<Chore>, String> + Send>;
/// Does one task and passes on how far it is, from 0 to 1. The error is for the
/// person.
type Run = Box<dyn FnMut(&Chore, &dyn Fn(Option<f64>)) -> Result<Ran, String> + Send>;

pub struct Chores {
    id: StepId,
    list: List,
    run: Run,
    offered: Vec<Chore>,
}

impl Chores {
    pub fn new(id: StepId, list: List, run: Run) -> Self {
        Self { id, list, run, offered: Vec::new() }
    }
}

impl Step for Chores {
    fn id(&self) -> StepId {
        self.id
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered = (self.list)()?;
        Ok(self
            .offered
            .iter()
            .map(|chore| {
                let mut item =
                    Item::new(chore.key.clone(), self.id, chore.fix.clone(), chore.text.clone());
                item.count = 1;
                item.ticked = chore.ticked;
                item
            })
            .collect())
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let mut done = Done::default();
        let wanted: Vec<_> = self
            .offered
            .iter()
            .filter(|chore| chosen.iter().any(|choice| choice.ticked && choice.key == chore.key))
            .collect();
        // In hundredths, so that one long task still moves the bar.
        let total = Some(wanted.len() as u64 * 100);
        for (number, chore) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            let before = number as u64 * 100;
            ctx.report(before, total);
            let tell = |part: Option<f64>| {
                if let Some(part) = part {
                    ctx.report(before + (part.clamp(0.0, 1.0) * 100.0) as u64, total);
                }
            };
            match (self.run)(chore, &tell) {
                Ok(ran) => {
                    done.count += 1;
                    done.notes.extend(ran.found);
                    if ran.restart {
                        done.after_restart.push(chore.text.clone());
                    }
                }
                Err(reason) => done.failed.push(Failed { text: chore.text.clone(), reason }),
            }
        }
        Ok(done)
    }
}

//! Folders of program libraries that nothing uses any more. None starts out
//! ticked, and what is moved waits in the holding area, from where it can be
//! brought back.

use hu_cleaner::BatchId;
use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoSupport};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// One folder that passed every check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orphaned {
    /// Its full path, as people know it.
    pub folder: String,
    pub bytes: u64,
    pub files: u64,
}

/// How moving the ticked folders went.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub files: u64,
    pub bytes: u64,
    /// Files that stayed, for example because they changed.
    pub left_alone: u64,
    pub batch: Option<BatchId>,
    /// Folders that stayed whole, and why, in words for the person.
    pub stayed: Vec<(String, String)>,
}

type List = Box<dyn FnMut() -> Result<Vec<Orphaned>, String> + Send>;
/// Checks the folders again and moves those that still pass, in one batch.
type Move = Box<dyn FnMut(&[String]) -> Result<Moved, String> + Send>;

pub struct Leftovers {
    list: List,
    hold: Move,
    offered: Vec<(String, Orphaned)>,
}

impl Leftovers {
    pub fn new(list: List, hold: Move) -> Self {
        Self { list, hold, offered: Vec::new() }
    }
}

fn words(folder: &str) -> TextRef {
    TextRef::new("deep.leftover-folder").with("folder", folder)
}

impl Step for Leftovers {
    fn id(&self) -> StepId {
        StepId::Leftovers
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        Ok((self.list)()?
            .into_iter()
            .map(|orphan| {
                let key = format!("leftover/{}", orphan.folder);
                // Not low risk: that nothing points here is strong, not proof.
                let fix = Fix::new(
                    "clean.leftover-folder",
                    ActionGroup::Cleanup,
                    Risk::Medium,
                    UndoSupport::Limited,
                );
                let mut item =
                    Item::new(key.clone(), StepId::Leftovers, fix, words(&orphan.folder));
                item.count = orphan.files;
                item.bytes = orphan.bytes;
                self.offered.push((key, orphan));
                item
            })
            .collect())
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let wanted: Vec<String> = self
            .offered
            .iter()
            .filter(|(key, _)| chosen.iter().any(|choice| choice.ticked && choice.key == *key))
            .map(|(_, orphan)| orphan.folder.clone())
            .collect();
        if wanted.is_empty() || !ctx.carry_on() {
            return Ok(Done::default());
        }
        let moved = (self.hold)(&wanted)?;
        Ok(Done {
            count: moved.files,
            bytes: moved.bytes,
            left_alone: moved.left_alone,
            batch: moved.batch,
            failed: moved
                .stayed
                .into_iter()
                .map(|(folder, reason)| Failed { text: words(&folder), reason })
                .collect(),
            ..Done::default()
        })
    }
}

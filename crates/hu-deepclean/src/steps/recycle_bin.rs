//! The recycle bin. Windows empties it for good.

use std::io;

use hu_cleaner::recycle_bin::{self, RecycleBin};
use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoSupport};

use crate::{Choice, Ctx, Done, Item, Step, StepId};

const KEY: &str = "recycle-bin";

/// What the step needs from Windows.
pub trait Bin: Send {
    fn look(&self) -> io::Result<RecycleBin>;
    fn empty_for_good(&self) -> io::Result<()>;
}

/// The bin of this PC.
pub struct ThisBin;

impl Bin for ThisBin {
    fn look(&self) -> io::Result<RecycleBin> {
        recycle_bin::look()
    }

    fn empty_for_good(&self) -> io::Result<()> {
        recycle_bin::empty_for_good()
    }
}

pub struct Emptying<B> {
    bin: B,
    seen: Option<RecycleBin>,
}

impl<B: Bin> Emptying<B> {
    pub fn new(bin: B) -> Self {
        Self { bin, seen: None }
    }

    fn look(&self) -> Result<RecycleBin, String> {
        self.bin
            .look()
            .map_err(|error| format!("Windows didn't say what the recycle bin holds: {error}"))
    }
}

impl<B: Bin> Step for Emptying<B> {
    fn id(&self) -> StepId {
        StepId::RecycleBin
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.seen = None;
        let found = self.look()?;
        if found.items == 0 {
            return Ok(Vec::new());
        }
        self.seen = Some(found);
        let fix =
            Fix::new("fix.deep.recycle-bin", ActionGroup::Cleanup, Risk::High, UndoSupport::None);
        let mut item = Item::new(KEY, StepId::RecycleBin, fix, TextRef::new("deep.recycle-bin"));
        item.count = found.items;
        item.bytes = found.bytes;
        Ok(vec![item])
    }

    fn apply(&mut self, chosen: &[Choice], ctx: &Ctx<'_>) -> Result<Done, String> {
        let wanted = chosen.iter().any(|choice| choice.key == KEY && choice.ticked);
        let (true, Some(seen)) = (wanted, self.seen) else { return Ok(Done::default()) };
        if !ctx.carry_on() {
            return Ok(Done::default());
        }
        let now = self.look()?;
        if now.items > seen.items || now.bytes > seen.bytes {
            // Something was thrown away after the person looked. They haven't
            // agreed to lose that.
            return Err("The recycle bin got fuller after the scan, so it wasn't emptied. \
                        Scan again to include what's new."
                .to_owned());
        }
        self.bin
            .empty_for_good()
            .map_err(|error| format!("Windows couldn't empty the recycle bin: {error}"))?;
        Ok(Done { count: now.items, bytes: now.bytes, ..Done::default() })
    }
}

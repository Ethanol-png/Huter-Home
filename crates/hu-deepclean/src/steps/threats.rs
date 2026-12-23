//! What the malware scanner flags. None of it starts out ticked, and a file that
//! is moved to quarantine can be brought back from there.

use std::sync::atomic::AtomicBool;

use hu_core::{ActionGroup, Fix, Risk, TextRef, UndoSupport};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// One flagged file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Threat {
    /// The scanner's number for it, in this scan only.
    pub id: u32,
    /// Where it is, as people know it.
    pub path: String,
    /// The rule that flagged it.
    pub rule: String,
    pub sort: Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Malware,
    /// Adware and other programs people rarely want.
    Unwanted,
    /// A harmless file made for testing antivirus programs.
    Test,
    /// Only flagged by a rule that flagged many other files too.
    ProbablyMistaken,
}

/// Looks at the places malware hides. It stops when the flag is set and says how
/// many files it has checked. The error is for the person.
type Scan =
    Box<dyn FnMut(&AtomicBool, &(dyn Fn(u64) + Sync)) -> Result<Vec<Threat>, String> + Send>;
/// Moves one file of the last scan to quarantine. The error is for the person.
type Quarantine = Box<dyn FnMut(u32) -> Result<(), String> + Send>;

pub struct Threats {
    scan: Scan,
    quarantine: Quarantine,
    offered: Vec<(String, Threat)>,
}

impl Threats {
    pub fn new(scan: Scan, quarantine: Quarantine) -> Self {
        Self { scan, quarantine, offered: Vec::new() }
    }
}

fn words(threat: &Threat) -> TextRef {
    let id = match threat.sort {
        Sort::Malware => "deep.threat",
        Sort::Unwanted => "deep.threat-unwanted",
        Sort::Test => "deep.threat-test",
        Sort::ProbablyMistaken => "deep.threat-mistaken",
    };
    TextRef::new(id).with("file", &threat.path).with("rule", &threat.rule)
}

impl Step for Threats {
    fn id(&self) -> StepId {
        StepId::Threats
    }

    fn find(&mut self, ctx: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        let found = (self.scan)(&ctx.switches.end_step, &|checked| {
            ctx.report(checked, None);
            // Waits here while the run is paused.
            ctx.carry_on();
        })?;
        Ok(found
            .into_iter()
            .map(|threat| {
                let key = format!("threat/{}", threat.path);
                let fix = Fix::new(
                    "scan.quarantine",
                    ActionGroup::Quarantine,
                    Risk::Low,
                    UndoSupport::Full,
                );
                let mut item = Item::new(key.clone(), StepId::Threats, fix, words(&threat));
                item.count = 1;
                self.offered.push((key, threat));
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
        for (number, (_, threat)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, total);
            match (self.quarantine)(threat.id) {
                Ok(()) => done.count += 1,
                Err(reason) => done.failed.push(Failed { text: words(threat), reason }),
            }
        }
        ctx.report(done.count + done.failed.len() as u64, total);
        Ok(done)
    }
}

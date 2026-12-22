//! The checks, in two steps. [`Repairs`] runs them first and offers to put right
//! what Hüter can. [`Health`] lists what needs the person, and runs the checks
//! again at the end, so that the report shows the PC as it is then.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hu_core::{ActionGroup, Finding, Fix, Risk, UndoSupport};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// Runs the app's checks. The app keeps the findings, for the health score.
type Checks = Box<dyn FnMut() -> Result<Vec<Finding>, String> + Send>;

/// Makes the fix that a finding offers. Returns the id of its line in the undo
/// history, if there is one. The error is for the person.
type Repair = Box<dyn FnMut(&Finding, &Fix) -> Result<Option<String>, String> + Send>;

/// Updates have their own step, which lists them app by app.
const LISTED_ELSEWHERE: &str = "updates.apps";

struct Looked {
    checks: Checks,
    /// What [`Repairs`] saw in this scan, so that the checks run once.
    found: Vec<Finding>,
}

#[derive(Clone)]
struct Shared(Arc<Mutex<Looked>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Looked> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Repairs {
    shared: Shared,
    repair: Repair,
    offered: Vec<(String, Finding, Fix)>,
}

pub struct Health {
    shared: Shared,
}

impl Health {
    /// The two steps that share one run of the checks.
    pub fn split(checks: Checks, repair: Repair) -> (Repairs, Self) {
        let shared = Shared(Arc::new(Mutex::new(Looked { checks, found: Vec::new() })));
        (Repairs { shared: shared.clone(), repair, offered: Vec::new() }, Self { shared })
    }
}

impl Step for Repairs {
    fn id(&self) -> StepId {
        StepId::Fixes
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        let mut looked = self.shared.lock();
        looked.found = (looked.checks)()?;
        let fixable = looked.found.iter().filter(|finding| finding.status.needs_action());
        Ok(fixable
            .filter_map(|finding| {
                let fix = finding.fix.clone()?;
                let key = format!("fix/{}", finding.id);
                self.offered.push((key.clone(), finding.clone(), fix.clone()));
                let mut item = Item::new(key, StepId::Fixes, fix, finding.text.clone());
                item.count = 1;
                Some(item)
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
        let total = Some(wanted.len() as u64);
        for (number, (_, finding, fix)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, total);
            match (self.repair)(finding, fix) {
                Ok(change) => {
                    done.count += 1;
                    // What can't be undone stays out of "Undo all".
                    if fix.undo != UndoSupport::None {
                        done.changes.extend(change);
                    }
                }
                Err(reason) => done.failed.push(Failed { text: finding.text.clone(), reason }),
            }
        }
        ctx.report(done.count + done.failed.len() as u64, total);
        Ok(done)
    }
}

impl Step for Health {
    fn id(&self) -> StepId {
        StepId::Health
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        let mut looked = self.shared.lock();
        // Empty if the first step didn't get there.
        let mut findings = std::mem::take(&mut looked.found);
        if findings.is_empty() {
            findings = (looked.checks)()?;
        }
        Ok(findings
            .iter()
            .filter(|finding| finding.status.needs_action() && finding.fix.is_none())
            .filter(|finding| finding.id != LISTED_ELSEWHERE)
            .map(|finding| {
                let fix =
                    Fix::new("fix.deep.look", ActionGroup::NeedsYou, Risk::Low, UndoSupport::None);
                let mut item = Item::new(
                    format!("health/{}", finding.id),
                    StepId::Health,
                    fix,
                    finding.text.clone(),
                );
                item.settings = Some(finding.id.clone());
                item.count = 1;
                item
            })
            .collect())
    }

    /// Nothing can be ticked here. This looks at how the PC is after the changes.
    fn apply(&mut self, _: &[Choice], _: &Ctx<'_>) -> Result<Done, String> {
        (self.shared.lock().checks)()?;
        Ok(Done::default())
    }
}

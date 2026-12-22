//! The checks. What they find that needs the person is listed, not ticked:
//! there is nothing Deep Clean can do about it on its own.

use hu_core::{ActionGroup, Finding, Fix, Risk, UndoSupport};

use crate::{Choice, Ctx, Done, Item, Step, StepId};

/// Runs the app's checks. The app keeps the findings, for the health score.
type Checks = Box<dyn FnMut() -> Result<Vec<Finding>, String> + Send>;

pub struct Health {
    checks: Checks,
}

impl Health {
    pub fn new(checks: Checks) -> Self {
        Self { checks }
    }
}

impl Step for Health {
    fn id(&self) -> StepId {
        StepId::Health
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        let findings = (self.checks)()?;
        Ok(findings
            .iter()
            .filter(|finding| finding.status.needs_action())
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

    fn apply(&mut self, _: &[Choice], _: &Ctx<'_>) -> Result<Done, String> {
        Ok(Done::default())
    }
}

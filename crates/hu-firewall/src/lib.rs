//! Blocks apps and places with the firewall that Windows already has, and
//! switches to stricter settings on the road. See the README for the rules.

mod actions;
pub mod fake;
mod pc;
mod rule;

use std::sync::Arc;

use hu_fix::Actions;

pub use actions::{
    App, Block, LetIn, LockDown, Networks, RemoveRule, SetKind, TravelMode, WhichKind, WhichRule,
};
pub use pc::{Kind, Network, Pc, Profiles, this_pc};
pub use rule::{Direction, GROUP, OwnRule, Rule, Target, Verdict, own_rules};

/// Everything in this crate, for the service.
pub fn actions(pc: &Arc<dyn Pc>) -> Actions {
    Actions::new()
        .with(Block(Arc::clone(pc)))
        .with(LetIn(Arc::clone(pc)))
        .with(RemoveRule(Arc::clone(pc)))
        .with(LockDown(Arc::clone(pc)))
        .with(SetKind(Arc::clone(pc)))
        .with(TravelMode(Arc::clone(pc)))
}

/// Removes every rule Hüter made. For the uninstaller.
pub fn remove_own_rules(pc: &dyn Pc) -> Result<(), hu_fix::Problem> {
    pc.rules()?.iter().try_for_each(|rule| pc.remove(&rule.name))
}

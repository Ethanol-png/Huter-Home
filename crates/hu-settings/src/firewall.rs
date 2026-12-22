use std::sync::Arc;

use hu_fix::{About, Action, Problem, Reach};
use serde::{Deserialize, Serialize};

use crate::Windows;

/// Whether Windows' firewall is on, for each kind of network it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Firewall {
    pub public: bool,
    pub private: bool,
    pub work: bool,
}

pub struct TurnOnFirewall(pub Arc<dyn Windows>);

impl Action for TurnOnFirewall {
    const NAME: &'static str = "firewall.turn-on";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Firewall;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About::protective("settings.done.firewall"))
    }

    fn read(&self, (): &()) -> Result<Firewall, Problem> {
        self.0.firewall()
    }

    fn is_done(&self, (): &(), now: &Firewall) -> bool {
        now.public && now.private && now.work
    }

    fn apply(&self, (): &(), _: &Firewall) -> Result<(), Problem> {
        self.0.set_firewall(Firewall { public: true, private: true, work: true })
    }

    fn restore(&self, (): &(), before: &Firewall) -> Result<(), Problem> {
        self.0.set_firewall(*before)
    }
}

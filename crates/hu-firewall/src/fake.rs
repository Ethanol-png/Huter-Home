//! A pretend PC for tests.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hu_fix::Problem;

use crate::rule::key_of;
use crate::{Kind, Network, Pc, Profiles, Rule};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub rules: Vec<Rule>,
    pub refuses_all: Profiles,
    /// Every network Windows knows, and whether this PC is on it.
    pub networks: Vec<(Network, bool)>,
}

#[derive(Default)]
pub struct FakePc(Mutex<State>);

impl FakePc {
    pub fn new(state: State) -> Self {
        Self(Mutex::new(state))
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Pc for FakePc {
    fn rules(&self) -> Result<Vec<Rule>, Problem> {
        Ok(self.state().rules.iter().filter(|r| key_of(&r.name).is_some()).cloned().collect())
    }

    fn add(&self, rule: &Rule) -> Result<(), Problem> {
        self.state().rules.push(rule.clone());
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), Problem> {
        if key_of(name).is_none() {
            return Err(Problem::bad_request("another program made this rule"));
        }
        self.state().rules.retain(|rule| rule.name != name);
        Ok(())
    }

    fn refuses_all(&self) -> Result<Profiles, Problem> {
        Ok(self.state().refuses_all)
    }

    fn set_refuses_all(&self, on: Profiles) -> Result<(), Problem> {
        self.state().refuses_all = on;
        Ok(())
    }

    fn networks(&self) -> Result<Vec<Network>, Problem> {
        Ok(self.state().networks.iter().filter(|(_, on)| *on).map(|(n, _)| n.clone()).collect())
    }

    fn kind(&self, id: &str) -> Result<Option<Kind>, Problem> {
        Ok(self.state().networks.iter().find(|(n, _)| n.id == id).map(|(n, _)| n.kind))
    }

    fn set_kind(&self, id: &str, kind: Kind) -> Result<(), Problem> {
        let mut state = self.state();
        let network = state.networks.iter_mut().find(|(n, _)| n.id == id);
        let (network, _) = network.ok_or_else(|| Problem::bad_request("no such network"))?;
        if network.kind == Kind::Work {
            return Err(Problem::Managed);
        }
        network.kind = kind;
        Ok(())
    }

    fn lets_in(&self, _: &Path, _: u16) -> Result<Option<bool>, Problem> {
        Ok(None)
    }
}

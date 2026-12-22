use std::collections::BTreeMap;

use hu_core::{Fix, TextRef};
use serde_json::Value;

use crate::{About, Action, Look, Problem, Reach, Tell};

/// The fixed list of what an engine can do.
#[derive(Default)]
pub struct Actions {
    actions: BTreeMap<&'static str, Box<dyn AnyAction>>,
    looks: BTreeMap<&'static str, Box<dyn AnyLook>>,
}

impl Actions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an action. Two with the same name are a mistake in the program, and
    /// it stops.
    #[must_use]
    pub fn with<A: Action>(mut self, action: A) -> Self {
        let old = self.actions.insert(A::NAME, Box::new(action));
        assert!(old.is_none(), "two actions are called {}", A::NAME);
        self
    }

    #[must_use]
    pub fn with_look<L: Look>(mut self, look: L) -> Self {
        let old = self.looks.insert(L::NAME, Box::new(look));
        assert!(old.is_none(), "two looks are called {}", L::NAME);
        self
    }

    /// Adds everything from another list.
    #[must_use]
    pub fn and(mut self, other: Actions) -> Self {
        for (name, action) in other.actions {
            assert!(self.actions.insert(name, action).is_none(), "two actions are called {name}");
        }
        for (name, look) in other.looks {
            assert!(self.looks.insert(name, look).is_none(), "two looks are called {name}");
        }
        self
    }

    /// Keeps the actions that run in one place.
    #[must_use]
    pub fn only(mut self, reach: Reach) -> Self {
        self.actions.retain(|_, action| action.reach() == reach);
        if reach == Reach::User {
            self.looks.clear();
        }
        self
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.actions.keys().copied()
    }

    pub fn about(&self, name: &str, params: &Value) -> Result<About, Problem> {
        self.action(name)?.about(params)
    }

    pub fn offer(&self, name: &str, params: &Value) -> Result<Fix, Problem> {
        self.action(name)?.offer(params)
    }

    pub fn look(&self, name: &str, params: &Value) -> Result<Value, Problem> {
        self.looks
            .get(name)
            .ok_or_else(|| Problem::bad_request(format!("there is no {name:?}")))?
            .look(params)
    }

    pub(crate) fn action(&self, name: &str) -> Result<&dyn AnyAction, Problem> {
        self.actions
            .get(name)
            .map(|action| &**action)
            .ok_or_else(|| Problem::bad_request(format!("there is no {name:?}")))
    }
}

/// An [`Action`] with its types hidden behind JSON.
pub(crate) trait AnyAction: Send + Sync {
    fn reach(&self) -> Reach;
    fn about(&self, params: &Value) -> Result<About, Problem>;
    fn offer(&self, params: &Value) -> Result<Fix, Problem>;
    fn read(&self, params: &Value) -> Result<Value, Problem>;
    fn is_done(&self, params: &Value, now: &Value) -> Result<bool, Problem>;
    fn apply(&self, params: &Value, before: &Value, tell: Tell<'_>) -> Result<(), Problem>;
    fn restore(&self, params: &Value, before: &Value) -> Result<(), Problem>;
    fn same(&self, a: &Value, b: &Value) -> Result<bool, Problem>;
    fn interrupted(&self, params: &Value) -> Option<TextRef>;
}

impl<A: Action> AnyAction for A {
    fn reach(&self) -> Reach {
        A::REACH
    }

    fn about(&self, params: &Value) -> Result<About, Problem> {
        Action::about(self, &params_of::<A::Params>(params)?)
    }

    fn offer(&self, params: &Value) -> Result<Fix, Problem> {
        Action::offer(self, &params_of::<A::Params>(params)?)
    }

    fn read(&self, params: &Value) -> Result<Value, Problem> {
        let state = Action::read(self, &params_of::<A::Params>(params)?)?;
        serde_json::to_value(state).map_err(Problem::failed)
    }

    fn is_done(&self, params: &Value, now: &Value) -> Result<bool, Problem> {
        Ok(Action::is_done(self, &params_of::<A::Params>(params)?, &state_of::<A::State>(now)?))
    }

    fn apply(&self, params: &Value, before: &Value, tell: Tell<'_>) -> Result<(), Problem> {
        let (params, before) = (params_of::<A::Params>(params)?, state_of::<A::State>(before)?);
        self.apply_telling(&params, &before, tell)
    }

    fn restore(&self, params: &Value, before: &Value) -> Result<(), Problem> {
        Action::restore(self, &params_of::<A::Params>(params)?, &state_of::<A::State>(before)?)
    }

    fn same(&self, a: &Value, b: &Value) -> Result<bool, Problem> {
        Ok(state_of::<A::State>(a)? == state_of::<A::State>(b)?)
    }

    fn interrupted(&self, params: &Value) -> Option<TextRef> {
        Action::interrupted(self, &params_of::<A::Params>(params).ok()?)
    }
}

trait AnyLook: Send + Sync {
    fn look(&self, params: &Value) -> Result<Value, Problem>;
}

impl<L: Look> AnyLook for L {
    fn look(&self, params: &Value) -> Result<Value, Problem> {
        let answer = Look::look(self, &params_of::<L::Params>(params)?)?;
        serde_json::to_value(answer).map_err(Problem::failed)
    }
}

fn params_of<T: serde::de::DeserializeOwned>(params: &Value) -> Result<T, Problem> {
    serde_json::from_value(params.clone()).map_err(Problem::bad_request)
}

/// A state was written by this program, but maybe by another version of it.
fn state_of<T: serde::de::DeserializeOwned>(state: &Value) -> Result<T, Problem> {
    serde_json::from_value(state.clone())
        .map_err(|error| Problem::failed(format!("the saved state can't be read: {error}")))
}

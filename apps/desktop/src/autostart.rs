//! "Start Hüter with Windows", which is off until the person switches it on.
//! It is a change like any other: it is in the undo history.

use std::sync::Arc;

use hu_core::{ActionGroup, Needs, Risk, UndoSupport};
use hu_fix::{About, Action, Actions, Approval, Problem, Reach};
use hu_settings::{Data, Hive, Place, Windows};
use serde::{Deserialize, Serialize};

pub const NAME: &str = "hueter.start-with-windows";
/// Given by Windows at sign-in: start without opening the window.
pub const QUIET: &str = "--quiet";

const VALUE: &str = "HueterHome";
const RUN: Place = Place {
    hive: Hive::CurrentUser,
    key: r"Software\Microsoft\Windows\CurrentVersion\Run",
    name: VALUE,
};
/// Where Windows notes that the person switched a startup item off.
const APPROVED: Place = Place {
    hive: Hive::CurrentUser,
    key: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    name: VALUE,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    run: Option<Data>,
    approved: Option<Data>,
}

struct StartWithWindows {
    windows: Arc<dyn Windows>,
    /// What Windows is to run.
    command: String,
}

impl StartWithWindows {
    fn state(&self) -> Result<State, Problem> {
        Ok(State { run: self.windows.value(RUN)?, approved: self.windows.value(APPROVED)? })
    }

    fn write(&self, state: &State) -> Result<(), Problem> {
        self.windows.set_value(RUN, state.run.as_ref())?;
        self.windows.set_value(APPROVED, state.approved.as_ref())
    }
}

/// Windows marks a switched-off startup item with an odd first byte.
fn switched_off(approved: Option<&Data>) -> bool {
    matches!(approved, Some(Data::Other { bytes, .. }) if bytes.first().is_some_and(|b| b & 1 == 1))
}

fn is_on(state: &State) -> bool {
    state.run.is_some() && !switched_off(state.approved.as_ref())
}

impl Action for StartWithWindows {
    const NAME: &'static str = NAME;
    const REACH: Reach = Reach::User;
    type Params = Wanted;
    type State = State;

    fn about(&self, wanted: &Wanted) -> Result<About, Problem> {
        Ok(About {
            group: ActionGroup::Settings,
            risk: Risk::Low,
            undo: UndoSupport::Full,
            needs: Needs::default(),
            approval: Approval::Never,
            done: if wanted.on { "watch.autostart.done.on" } else { "watch.autostart.done.off" }
                .into(),
        })
    }

    fn read(&self, _: &Wanted) -> Result<State, Problem> {
        self.state()
    }

    fn is_done(&self, wanted: &Wanted, now: &State) -> bool {
        if wanted.on {
            is_on(now) && now.run == Some(Data::Text(self.command.clone()))
        } else {
            now.run.is_none()
        }
    }

    fn apply(&self, wanted: &Wanted, before: &State) -> Result<(), Problem> {
        let run = wanted.on.then(|| Data::Text(self.command.clone()));
        // A leftover "switched off" mark would keep it from starting.
        let approved = before.approved.clone().filter(|mark| !switched_off(Some(mark)));
        self.write(&State { run, approved })
    }

    fn restore(&self, _: &Wanted, before: &State) -> Result<(), Problem> {
        self.write(before)
    }
}

/// The command line for the program at `program`.
fn command_for(program: &std::path::Path) -> String {
    format!("\"{}\" {QUIET}", program.display())
}

/// Nothing if Hüter can't tell where its own program is.
pub fn actions(windows: &Arc<dyn Windows>) -> Actions {
    match std::env::current_exe() {
        Ok(program) => Actions::new().with(StartWithWindows {
            windows: Arc::clone(windows),
            command: command_for(&program),
        }),
        Err(_) => Actions::new(),
    }
}

/// Whether Windows starts Hüter at sign-in, or `None` if that can't be read.
pub fn is_switched_on(windows: &dyn Windows) -> Option<bool> {
    let state = State { run: windows.value(RUN).ok()?, approved: windows.value(APPROVED).ok()? };
    Some(is_on(&state))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use hu_settings::fake::Fake;

    use super::*;

    fn action(windows: &Arc<Fake>) -> StartWithWindows {
        let windows: Arc<dyn Windows> = windows.clone();
        StartWithWindows { windows, command: command_for("C:/Hueter/huter-home.exe".as_ref()) }
    }

    #[test]
    fn switching_on_and_back_leaves_the_pc_as_it_was() {
        let windows = Arc::new(Fake::default());
        let action = action(&windows);
        let wanted = Wanted { on: true };
        let before = action.read(&wanted).unwrap();
        assert!(!action.is_done(&wanted, &before));

        action.apply(&wanted, &before).unwrap();
        assert!(action.is_done(&wanted, &action.read(&wanted).unwrap()));
        assert_eq!(is_switched_on(&*windows), Some(true));

        action.restore(&wanted, &before).unwrap();
        assert_eq!(action.read(&wanted).unwrap(), before);
    }

    #[test]
    fn switched_off_in_windows_counts_as_off_and_can_be_switched_on_again() {
        let windows = Arc::new(Fake::default());
        let action = action(&windows);
        let wanted = Wanted { on: true };
        action.apply(&wanted, &action.read(&wanted).unwrap()).unwrap();
        let mark = Data::Other { kind: 3, bytes: vec![3, 0, 0, 0] };
        windows.set_value(APPROVED, Some(&mark)).unwrap();
        assert_eq!(is_switched_on(&*windows), Some(false));

        action.apply(&wanted, &action.read(&wanted).unwrap()).unwrap();
        assert_eq!(is_switched_on(&*windows), Some(true));
    }
}

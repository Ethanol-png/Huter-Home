//! Newer versions of installed apps. There is no way back from an update, so
//! none is ticked for the person.

use hu_core::{Fix, TextRef};

use crate::{Choice, Ctx, Done, Failed, Item, Step, StepId};

/// One app with a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The package manager's name for the app.
    pub id: String,
    pub name: String,
    pub installed: String,
    pub available: String,
    /// The offer of the update, as the action describes itself.
    pub fix: Fix,
}

type List = Box<dyn FnMut() -> Result<Vec<Pending>, String> + Send>;
/// Installs one update. The error is for the person.
type Install = Box<dyn FnMut(&Pending) -> Result<(), String> + Send>;

pub struct AppUpdates {
    list: List,
    install: Install,
    offered: Vec<(String, Pending)>,
}

impl AppUpdates {
    pub fn new(list: List, install: Install) -> Self {
        Self { list, install, offered: Vec::new() }
    }
}

fn words(app: &Pending) -> TextRef {
    TextRef::new("deep.app-update")
        .with("app", &app.name)
        .with("installed", &app.installed)
        .with("available", &app.available)
}

impl Step for AppUpdates {
    fn id(&self) -> StepId {
        StepId::Updates
    }

    fn find(&mut self, _: &Ctx<'_>) -> Result<Vec<Item>, String> {
        self.offered.clear();
        Ok((self.list)()?
            .into_iter()
            .map(|app| {
                let key = format!("update/{}", app.id);
                let mut item =
                    Item::new(key.clone(), StepId::Updates, app.fix.clone(), words(&app));
                item.count = 1;
                item.ticked = false;
                self.offered.push((key, app));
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
        for (number, (_, app)) in wanted.iter().enumerate() {
            if !ctx.carry_on() {
                break;
            }
            ctx.report(number as u64, total);
            match (self.install)(app) {
                Ok(()) => done.count += 1,
                Err(reason) => done.failed.push(Failed { text: words(app), reason }),
            }
        }
        ctx.report(done.count + done.failed.len() as u64, total);
        Ok(done)
    }
}

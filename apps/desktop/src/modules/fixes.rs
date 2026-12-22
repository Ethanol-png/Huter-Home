//! Changes that the person clicked, from any screen.

use hu_core::{Catalog, PlainWords};
use hu_fix::Problem;
use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Channel;

use super::undo::Change;
use crate::fixes;
use crate::jobs::{background, send};

/// Why something didn't work, in words for the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct Trouble {
    /// Which problem it is, such as `fix.problem.changed-since`. Empty for one
    /// that has no name.
    pub id: String,
    pub title: String,
    pub means: String,
}

impl Trouble {
    pub fn new(problem: &Problem, catalog: &Catalog) -> Self {
        let text = problem.text();
        let PlainWords { title, means, .. } = catalog.words(&text);
        Self { id: text.id, title, means }
    }
}

impl From<String> for Trouble {
    fn from(means: String) -> Self {
        Self { id: String::new(), title: "That didn't work".to_owned(), means }
    }
}

/// Makes a change and returns its line in the undo history, or nothing if
/// there was nothing to change. The screen can only name an action from the fixed
/// list, and the action checks its parameters.
#[tauri::command]
pub async fn change_make(
    action: String,
    params: Value,
    finding: String,
    language: String,
    progress: Channel<Option<f64>>,
) -> Result<Option<Change>, Trouble> {
    let work = move || {
        let catalog = Catalog::load(&language).map_err(|error| error.to_string())?;
        let tell = |done| send(&progress, done);
        Ok(match fixes::apply(&action, &params, &finding, &tell) {
            Ok(record) => Ok(record.map(|record| Change::from_record(&record, &catalog))),
            Err(problem) => Err(Trouble::new(&problem, &catalog)),
        })
    };
    background(work).await?
}

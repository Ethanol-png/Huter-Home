//! Everything the app changed, and the way back.

use std::time::{Duration, SystemTime};

use hu_apps::keys;
use hu_cleaner::holding::{Batch, IfTaken, Reason};
use hu_cleaner::{BatchId, path_serde};
use hu_core::{Catalog, PlainWords, TextRef, UndoRecord, UndoState};
use hu_sysinfo::startup::change;
use serde::Serialize;
use time::OffsetDateTime;

use super::apps::REMOVE_KEY;
use super::clean::MovedView;
use super::fixes::Trouble;
use crate::fixes;
use crate::folders::{self, Cleaner};
use crate::jobs::background;

/// One line of the undo history.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Change {
    pub id: String,
    pub words: PlainWords,
    /// Set for files that wait in the holding area.
    pub held: Option<Held>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub can_undo: bool,
    pub undone: bool,
}

/// The whole undo history.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct History {
    /// Newest first.
    pub changes: Vec<Change>,
    /// Set if some changes couldn't be read, with the reason.
    pub missing: Option<Trouble>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Held {
    pub batch: BatchId,
    pub files: u64,
    pub bytes: u64,
    /// When the files go for good.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub until: OffsetDateTime,
}

fn from_batch(batch: &Batch, catalog: &Catalog) -> Change {
    let time =
        |seconds| OffsetDateTime::from(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
    let text = match batch.reason {
        Reason::Junk => "clean.done.junk",
        Reason::Duplicates => "clean.done.duplicates",
        Reason::LargeFiles => "clean.done.large-files",
        Reason::Leftovers => "clean.done.leftovers",
    };
    let text = TextRef::new(text).with("files", batch.files.to_string());
    Change {
        id: batch.id.to_string(),
        words: catalog.words(&text),
        held: Some(Held {
            batch: batch.id,
            files: batch.files,
            bytes: batch.bytes,
            until: time(batch.expires),
        }),
        at: time(batch.created),
        can_undo: true,
        undone: false,
    }
}

impl Change {
    pub fn from_record(record: &UndoRecord, catalog: &Catalog) -> Self {
        Self {
            id: record.id.clone(),
            words: catalog.words(&record.text),
            held: None,
            at: record.applied_at,
            can_undo: record.can_undo(OffsetDateTime::now_utc()),
            undone: matches!(record.undo, UndoState::Undone { .. }),
        }
    }
}

#[tauri::command]
pub async fn changes(language: String) -> Result<History, String> {
    background(move || list(&language)).await
}

/// Three lists in one: files in the holding area, startup items, and the changes
/// that `hu-fix` made in the app and in the service.
fn list(language: &str) -> Result<History, String> {
    let catalog = Catalog::load(language).map_err(|e| e.to_string())?;
    let batches = Cleaner::of_this_pc()?
        .holding
        .batches()
        .map_err(|error| format!("Hüter can't read the place where it keeps files: {error}"))?;
    let records = folders::changes()?
        .list
        .read()
        .map_err(|error| format!("Hüter can't read its list of changes: {error}"))?;
    let mut changes: Vec<Change> =
        batches.iter().map(|batch| from_batch(batch, &catalog)).collect();
    let (fixed, problem) = fixes::history();
    changes
        .extend(records.iter().chain(&fixed).map(|record| Change::from_record(record, &catalog)));
    changes.sort_by_key(|change| std::cmp::Reverse(change.at));
    let missing = problem.map(|problem| Trouble::new(&problem, &catalog));
    Ok(History { changes, missing })
}

/// Puts a setting back to what it was, and returns the new list. If it was changed
/// again in the meantime, it stays as it is unless `anyway` is set.
#[tauri::command]
pub async fn change_undo(
    id: String,
    anyway: Option<bool>,
    language: String,
) -> Result<History, Trouble> {
    let work = move || {
        if is_listed(&id)? {
            undo_change(&id)?;
        } else if let Err(problem) = fixes::undo(&id, anyway.unwrap_or(false)) {
            let catalog = Catalog::load(&language).map_err(|error| error.to_string())?;
            return Ok(Err(Trouble::new(&problem, &catalog)));
        }
        list(&language).map(Ok)
    };
    background(work).await?
}

/// Whether a change is in the app's own list, such as a startup item or what
/// removing an app left behind. The others were made by `hu-fix`.
fn is_listed(id: &str) -> Result<bool, String> {
    let records = folders::changes()?
        .list
        .read()
        .map_err(|error| format!("Hüter can't read its list of changes: {error}"))?;
    Ok(records.iter().any(|record| record.id == id))
}

/// Puts back one change, whichever list it is in. A choice made since then is
/// kept, and counts as not undone.
pub fn put_back_anywhere(id: &str) -> Result<(), String> {
    if is_listed(id)? {
        undo_change(id)
    } else {
        fixes::undo(id, false).map(|_| ()).map_err(|problem| problem.to_string())
    }
}

/// Puts one setting back and marks its line as undone.
pub fn undo_change(id: &str) -> Result<(), String> {
    let undoable = folders::changes()?;
    let mut records = undoable
        .list
        .read()
        .map_err(|error| format!("Hüter can't read its list of changes: {error}"))?;
    let now = OffsetDateTime::now_utc();
    let record = records
        .iter_mut()
        .find(|record| record.id == id && record.can_undo(now))
        .ok_or("This change can't be undone any more.")?;
    put_back(record)?;
    record.undo = UndoState::Undone { at: now };
    undoable
        .list
        .write(&records)
        .map_err(|error| format!("The setting is back, but the list isn't updated: {error}"))
}

fn put_back(record: &UndoRecord) -> Result<(), String> {
    let unknown = |_| "This version of Hüter can't undo this change.".to_owned();
    let failed = |reason: String| format!("It wasn't put back: {reason}.");
    let before = record.before.clone();
    if record.fix_id == REMOVE_KEY {
        let before: keys::Before = serde_json::from_value(before).map_err(unknown)?;
        return keys::undo(&before).map_err(|error| failed(error.to_string()));
    }
    let before: change::Before = serde_json::from_value(before).map_err(unknown)?;
    change::undo(&before).map_err(|error| failed(error.to_string()))
}

/// The first files of a clean, with where they came from.
#[tauri::command]
pub async fn held_files(batch: BatchId) -> Result<Vec<String>, String> {
    background(move || {
        let files = Cleaner::of_this_pc()?.holding.files(batch).map_err(gone)?;
        Ok(files.iter().take(200).map(|file| path_serde::readable(&file.path)).collect())
    })
    .await
}

fn gone(error: std::io::Error) -> String {
    format!("Hüter can't read these files any more: {error}")
}

/// Puts the files of a clean back. With `keep_both`, a file whose old place is
/// taken comes back next to the newer one, with "(restored)" in its name.
#[tauri::command]
pub async fn held_restore(batch: BatchId, keep_both: bool) -> Result<MovedView, String> {
    background(move || {
        let if_taken = if keep_both { IfTaken::KeepBoth } else { IfTaken::Skip };
        let restored =
            Cleaner::of_this_pc()?.holding.restore(batch, None, if_taken).map_err(gone)?;
        Ok(MovedView {
            batch: Some(batch),
            files: restored.files,
            bytes: restored.bytes,
            stopped: false,
            left_alone: restored.skipped.len() as u64,
            examples: restored.skipped.into_iter().take(100).collect(),
        })
    })
    .await
}

/// Deletes the files of a clean for good, to free the space now.
#[tauri::command]
pub async fn held_delete(batch: BatchId) -> Result<u64, String> {
    background(move || Cleaner::of_this_pc()?.holding.delete_forever(batch).map_err(gone)).await
}

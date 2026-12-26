use std::path::PathBuf;

use hu_core::{Catalog, Dashboard};
use hu_sysinfo::list_file::ListFile;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use time::OffsetDateTime;

use crate::checks::Checks;
use crate::folders;
use crate::jobs::background;
use crate::modules::router::Routers;

/// One score a day, for about three months.
const DAYS_KEPT: usize = 90;

/// The score as it was last seen on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "trust/"))]
pub struct ScoreDay {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub score: u8,
}

fn scores(data: PathBuf) -> ListFile<ScoreDay> {
    ListFile::new(data.join("scores.json"), DAYS_KEPT)
}

/// Keeps the newest score of each day. A damaged file is left as it is.
fn note(file: &ListFile<ScoreDay>, today: ScoreDay) -> std::io::Result<()> {
    let mut days = file.read()?;
    if days.last().is_some_and(|last| last.at.date() == today.at.date()) {
        days.pop();
    }
    days.push(today);
    days.drain(..days.len().saturating_sub(DAYS_KEPT));
    file.write(&days)
}

/// The score of each day Hüter was open. It only reads.
#[tauri::command]
pub async fn score_history() -> Result<Vec<ScoreDay>, String> {
    background(|| match folders::data() {
        Some(data) => scores(data)
            .read()
            .map_err(|error| format!("Hüter can't read the earlier scores: {error}")),
        None => Ok(Vec::new()),
    })
    .await
}

/// Runs every check and returns the overview. It only reads.
#[tauri::command]
pub async fn dashboard<R: Runtime>(
    app: AppHandle<R>,
    language: String,
    checks: State<'_, Checks>,
) -> Result<Dashboard, String> {
    let checks = checks.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = Catalog::load(&language).map_err(|e| e.to_string())?;
        let router = app.state::<Routers>().check();
        let dashboard = Dashboard::new(checks.run_with(router.as_slice()), &catalog);
        if let (Some(score), Some(data)) = (dashboard.overview.score, folders::data()) {
            // The history is a nicety: the overview doesn't fail for it.
            let _ = note(&scores(data), ScoreDay { at: OffsetDateTime::now_utc(), score });
        }
        Ok(dashboard)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::Duration;

    use super::*;

    #[test]
    fn one_score_is_kept_for_each_day() {
        let folder = tempfile::tempdir().unwrap();
        let file = scores(folder.path().to_path_buf());
        let noon = OffsetDateTime::from_unix_timestamp(1_800_000_000)
            .unwrap()
            .replace_time(time::Time::from_hms(12, 0, 0).unwrap());
        let day = |at, score| ScoreDay { at, score };
        note(&file, day(noon, 50)).unwrap();
        note(&file, day(noon + Duration::hours(1), 70)).unwrap();
        note(&file, day(noon + Duration::days(1), 80)).unwrap();
        let kept: Vec<u8> = file.read().unwrap().iter().map(|d| d.score).collect();
        assert_eq!(kept, [70, 80]);
    }
}

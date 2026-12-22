use hu_core::{Area, Evidence, Finding, Module, Status, TextRef};
use time::{Duration, OffsetDateTime};

use crate::LastScan;

/// After this, "nothing found" says little about today.
const STALE: Duration = Duration::days(30);

/// Turns the last scan into a line for the overview.
pub fn finding(last: Option<&LastScan>, now: OffsetDateTime) -> Finding {
    let new = |status, text: TextRef| {
        Finding::new("scan.last", Module::Scan, Area::Protection, status, text)
    };
    let Some(scan) = last else {
        return new(Status::Info, "scan.last.never".into());
    };
    let still_there = scan.still_there();
    let date = scan.started.date().to_string();
    let finding = if still_there > 0 {
        let text = TextRef::new("scan.last.found").with("files", still_there.to_string());
        new(Status::Urgent, text)
    } else if scan.stopped {
        new(Status::Info, "scan.last.stopped".into())
    } else if now - scan.started > STALE {
        new(Status::Info, TextRef::new("scan.last.old").with("date", date.clone()))
    } else {
        new(Status::Good, TextRef::new("scan.last.clean").with("files", scan.checked.to_string()))
    };
    finding
        .with_evidence(Evidence::new("Date", date))
        .with_evidence(Evidence::new("Files checked", scan.checked.to_string()))
        .with_evidence(Evidence::new("Not checked", scan.not_checked.to_string()))
        .with_evidence(Evidence::new("Threat data", scan.rules_version.clone()))
}

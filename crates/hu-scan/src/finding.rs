use hu_core::{Area, Evidence, Finding, Module, Status, TextRef};
use time::{Duration, OffsetDateTime};

use crate::report::Report;

/// After this, "nothing found" says little about today.
const STALE: Duration = Duration::days(30);

/// Turns the last scan into a line for the overview.
///
/// `still_there` is how many of the found files haven't been dealt with.
pub fn finding(last: Option<&Report>, still_there: usize, now: OffsetDateTime) -> Finding {
    let new = |status, text: TextRef| {
        Finding::new("scan.last", Module::Scan, Area::Protection, status, text)
    };
    let Some(report) = last else {
        return new(Status::Info, "scan.last.never".into());
    };
    let date = report.started.date().to_string();
    let finding = if still_there > 0 {
        let text = TextRef::new("scan.last.found").with("files", still_there.to_string());
        new(Status::Urgent, text)
    } else if report.stopped {
        new(Status::Info, "scan.last.stopped".into())
    } else if now - report.started > STALE {
        new(Status::Info, TextRef::new("scan.last.old").with("date", date.clone()))
    } else {
        new(Status::Good, TextRef::new("scan.last.clean").with("files", report.checked.to_string()))
    };
    finding
        .with_evidence(Evidence::new("Date", date))
        .with_evidence(Evidence::new("Files checked", report.checked.to_string()))
        .with_evidence(Evidence::new("Not checked", report.not_checked_total.to_string()))
        .with_evidence(Evidence::new("Threat data", report.rules_version.clone()))
}

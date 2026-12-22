#![allow(clippy::unwrap_used)]

use hu_core::{Catalog, Status};
use hu_scan::{Engine, Report, finding};
use time::{Duration, OffsetDateTime};

fn report(days_ago: i64, stopped: bool) -> Report {
    Report {
        started: OffsetDateTime::now_utc() - Duration::days(days_ago),
        seconds: 5,
        checked: 100,
        found: Vec::new(),
        not_checked: Vec::new(),
        not_checked_total: 0,
        stopped,
        engines: vec![Engine::Rules],
        rules_version: "1.0.0".into(),
    }
}

#[test]
fn only_a_finished_recent_scan_is_good_news() {
    let catalog = Catalog::load("en").unwrap();
    let now = OffsetDateTime::now_utc();
    for (last, still_there, status) in [
        (None, 0, Status::Info),
        (Some(report(0, false)), 0, Status::Good),
        (Some(report(0, true)), 0, Status::Info),
        (Some(report(31, false)), 0, Status::Info),
        (Some(report(31, true)), 2, Status::Urgent),
    ] {
        let finding = finding(last.as_ref(), still_there, now);
        assert_eq!(finding.status, status, "{finding:?}");
        assert!(catalog.contains(&finding.text.id), "no words for {}", finding.text.id);
    }
}

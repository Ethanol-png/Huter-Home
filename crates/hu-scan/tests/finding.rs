#![allow(clippy::unwrap_used)]

use hu_core::{Catalog, Status};
use hu_scan::{LastScan, finding};
use time::{Duration, OffsetDateTime};

fn scan(days_ago: i64, stopped: bool, open: usize) -> LastScan {
    LastScan {
        started: OffsetDateTime::now_utc() - Duration::days(days_ago),
        checked: 100,
        not_checked: 0,
        stopped,
        rules_version: "1.0.0".into(),
        // This file is there while its test runs.
        open: vec![std::env::current_exe().unwrap(); open],
    }
}

#[test]
fn only_a_finished_recent_scan_is_good_news() {
    let catalog = Catalog::load("en").unwrap();
    let now = OffsetDateTime::now_utc();
    for (last, status) in [
        (None, Status::Info),
        (Some(scan(0, false, 0)), Status::Good),
        (Some(scan(0, true, 0)), Status::Info),
        (Some(scan(31, false, 0)), Status::Info),
        (Some(scan(31, true, 2)), Status::Urgent),
    ] {
        let finding = finding(last.as_ref(), now);
        assert_eq!(finding.status, status, "{finding:?}");
        assert!(catalog.contains(&finding.text.id), "no words for {}", finding.text.id);
    }
}

//! Scans folders that are known to be harmless. Every hit is a mistake.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use hu_scan::Scanner;
use hu_scan::allow::AllowList;
use hu_scan::bundle::Bundle;
use hu_scan::pool::WorkerSetup;

use crate::Result;

pub fn clean(bundle: &Path, folders: &[&str]) -> Result<()> {
    let bundle = Bundle::open_shipped(bundle)?;
    let allowed = AllowList::open(Path::new("target/no-allowed-files"))?;
    let mut scanner = Scanner::new(WorkerSetup::beside_this_program()?, bundle, allowed);
    scanner.workers = std::thread::available_parallelism().map_or(2, usize::from);
    let folders: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    let report = scanner.scan(&folders, &AtomicBool::new(false), &|_| {})?;

    println!("{} files in {} seconds", report.checked, report.seconds);
    let mut reasons = std::collections::BTreeMap::<String, usize>::new();
    for item in &report.not_checked {
        *reasons.entry(format!("{:?}", item.why)).or_default() += 1;
    }
    println!("{} not checked, of the first ones: {reasons:?}", report.not_checked_total);
    for file in &report.found {
        let rules: Vec<_> = file.detections.iter().map(|d| d.rule.as_str()).collect();
        println!("FLAGGED {} by {}", file.path.display(), rules.join(", "));
    }
    if report.checked == 0 {
        return Err("no file was checked".into());
    }
    if report.found.is_empty() { Ok(()) } else { Err("harmless files were flagged".into()) }
}

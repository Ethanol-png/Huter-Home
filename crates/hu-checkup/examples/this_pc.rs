//! Prints what every check says about this PC, and how long it took. Reads
//! only. `cargo run -p hu-checkup --example this_pc`

use std::path::PathBuf;
use std::time::Instant;

use hu_checkup::{Browsers, checks};
use hu_core::{Catalog, run_checks};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = |name| std::env::var_os(name).map(PathBuf::from);
    let browsers = folder("LOCALAPPDATA")
        .zip(folder("APPDATA"))
        .map(|(local_app_data, roaming_app_data)| Browsers { local_app_data, roaming_app_data });
    let catalog = Catalog::load("en")?;
    let start = Instant::now();
    for check in checks(&hu_sysinfo::probe::this_pc(), browsers) {
        let begin = Instant::now();
        for finding in run_checks(&[check]) {
            let words = catalog.words(&finding.text);
            let ms = begin.elapsed().as_millis();
            println!("{ms:>6} ms  {:<9}  {}", format!("{:?}", finding.status), words.title);
            for evidence in finding.evidence.iter().filter(|evidence| !evidence.private) {
                println!("{:>22}{}: {}", "", evidence.label, evidence.value);
            }
        }
    }
    println!("{:>6} ms  in all", start.elapsed().as_millis());
    Ok(())
}

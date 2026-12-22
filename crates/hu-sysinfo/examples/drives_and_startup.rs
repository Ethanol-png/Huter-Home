//! Prints the drives and startup items of this PC. Reads only. Fails if the
//! drive that Windows is on isn't among them.
//! `cargo run -p hu-sysinfo --example drives_and_startup`

use hu_sysinfo::{drives, probe, startup};

fn main() {
    let drives = drives::list(&*probe::this_pc()).expect("the drives can be read");
    println!("{} drives", drives.len());
    for drive in &drives {
        println!("  {drive:?}");
    }
    let windows = std::env::var("SystemDrive").expect("Windows says where it is");
    assert!(
        drives.iter().flat_map(|drive| &drive.volumes).any(|v| windows.starts_with(v.letter)),
        "drive {windows} is missing"
    );
    match startup::list_this_pc() {
        Ok(startup) => {
            println!("Last start: {:?} ms, {:?}", startup.last_start_ms, startup.not_measured);
            for item in startup.items {
                println!("  {:?} {} on: {}", item.source, item.name, item.enabled);
            }
        }
        Err(error) => println!("Startup items can't be read: {error}"),
    }
}

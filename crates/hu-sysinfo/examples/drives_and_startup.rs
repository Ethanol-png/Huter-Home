//! Prints the drives and startup items of this PC. Reads only.
//! `cargo run -p hu-sysinfo --example drives_and_startup`

use hu_sysinfo::{drives, probe, startup};

fn main() {
    match drives::list(&*probe::this_pc()) {
        Ok(drives) => {
            println!("{} drives", drives.len());
            for drive in drives {
                println!("  {drive:?}");
            }
        }
        Err(error) => println!("The drives can't be read: {error}"),
    }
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

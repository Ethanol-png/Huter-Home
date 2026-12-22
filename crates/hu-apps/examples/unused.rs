//! Looks for unused program folders on this PC and says what it found. It only
//! reads, apart from a folder of its own that it makes and removes again.
//!
//! It searches twice: as of now, and as of 200 days from now, when nothing
//! counts as recently changed. The second list shows what would be named if
//! only "nothing points here" decided.

use std::fs;
use std::time::{Duration, Instant, SystemTime};

use hu_apps::{installed, unused};
use hu_cleaner::{Control, Locations};

const OWN: &str = "HueterUnusedExample";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let locations = Locations::of_this_pc();
    let probe = hu_sysinfo::probe::this_pc();
    let own =
        locations.local_app_data.as_ref().ok_or("no local app data")?.join("Programs").join(OWN);
    fs::create_dir_all(&own)?;
    fs::write(own.join("harmless.dll"), b"not a program")?;

    let started = Instant::now();
    let apps = installed::list(&*probe)?;
    let mut references = unused::references(&*probe, &apps, &locations);
    unused::add_shortcuts_and_tasks(&mut references, &locations);
    println!("Asked Windows in {:.1} s", started.elapsed().as_secs_f32());

    let mut own_listed = [false; 2];
    let later = SystemTime::now() + Duration::from_secs(200 * 24 * 60 * 60);
    for (run, (title, now)) in
        [("Now", SystemTime::now()), ("In 200 days", later)].into_iter().enumerate()
    {
        let started = Instant::now();
        let search = unused::find(
            &apps,
            &references,
            &locations,
            &unused::maker,
            &Control::unattended(),
            now,
        );
        println!(
            "\n{title}: {} folders in {:.1} s, couldn't check: {:?}",
            search.folders.len(),
            started.elapsed().as_secs_f32(),
            search.not_checked,
        );
        for folder in &search.folders {
            println!(
                "  {} ({} program files, {} bytes)",
                folder.folder, folder.programs, folder.bytes
            );
        }
        own_listed[run] = search.folders.iter().any(|folder| folder.folder.ends_with(OWN));
        assert!(search.not_checked.is_empty(), "something couldn't be asked");
    }
    fs::remove_dir_all(&own)?;
    assert_eq!(own_listed, [false, true], "a new folder is only named once it has gone quiet");
    Ok(())
}

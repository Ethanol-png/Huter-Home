//! Runs the PC speed test twice and prints how far apart the results are.
//! `cargo run --release -p hu-sysinfo --example speed`

use std::sync::atomic::AtomicBool;

use hu_sysinfo::speed::{Length, whole};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stop = AtomicBool::new(false);
    let drives = hu_sysinfo::drives::list(&*hu_sysinfo::probe::this_pc()).unwrap_or_else(|error| {
        eprintln!("The drives can't be listed: {error}");
        Vec::new()
    });
    let test = || whole::measure(&drives, &std::env::temp_dir(), &Length::NORMAL, &stop, &|_| {});
    let runs = [test()?, test()?].map(|tested| {
        for drive in tested.not_tested {
            println!("{} wasn't tested: {}", drive.volume, drive.reason);
        }
        let run = tested.run;
        let mut results = vec![
            ("Processor".to_owned(), run.cpu.one_core),
            ("Processor, all cores".to_owned(), run.cpu.all_cores),
            ("Memory, GB per second".to_owned(), run.memory.read_gb_per_s),
            ("Memory delay, ns".to_owned(), run.memory.delay_ns),
        ];
        for disk in run.disks {
            let mut add =
                |what: &str, speed| results.push((format!("{} {what}", disk.volume), speed));
            add("reading, MB per second", disk.read_mb_per_s);
            add("writing, MB per second", disk.write_mb_per_s);
            add("random reads per second", disk.random_reads_per_s);
            add("random writes per second", disk.random_writes_per_s);
        }
        results
    });
    for ((part, a), (_, b)) in runs[0].iter().zip(&runs[1]) {
        println!("{part:<32}{a:>14.1}{b:>14.1}{:>8.1}% apart", (a - b).abs() / a.max(*b) * 100.0);
    }
    Ok(())
}

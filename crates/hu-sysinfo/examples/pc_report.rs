//! Prints what the "This PC" screen shows, except the serial number. Reads
//! only. Fails if a part that every PC has can't be read.
//! `cargo run -p hu-sysinfo --example pc_report`

use std::time::Instant;

use hu_sysinfo::drives::card;
use hu_sysinfo::{about, battery, devices, probe, quiet};

fn timed<T>(what: &str, read: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = read();
    println!("\n{what}, {} ms", start.elapsed().as_millis());
    value
}

fn main() {
    let pc = probe::this_pc();
    for drive in timed("Drives", || card::cards(&*pc, None)).expect("the drives can be read") {
        println!("{drive:#?}");
    }
    let battery = timed("Battery", || battery::read(&*pc));
    println!("{:?}", battery.expect("Windows says whether there is a battery"));
    println!("{:#?}", timed("About", || about::read(&*pc)).expect("the PC can be read"));
    let serial = about::serial_number(&*pc).expect("the serial number can be read");
    println!("It has a serial number: {}", serial.is_some());
    let problems = timed("Problems", || devices::problems(&*pc));
    println!("{:#?}", problems.expect("the devices can be read"));
    let drivers = timed("Drivers", || devices::drivers(&*pc)).expect("the drivers can be read");
    println!("{} drivers", drivers.len());
    for driver in drivers.iter().filter(|driver| !driver.from_windows) {
        println!("{driver:?}");
    }
    assert!(!drivers.is_empty());
    println!("{:?}", timed("Quiet mode", quiet::busy).expect("Windows says what is on screen"));
}

//! Enters the sandbox and makes one attempt to do harm. Prints whether it worked.

use std::fs;
use std::process::Command;

fn main() {
    let attempt = std::env::args().nth(1).unwrap_or_default();
    let file = std::env::args().nth(2).unwrap_or_default();
    if let Err(error) = hu_scan_worker::sandbox::enter() {
        println!("no sandbox: {error}");
        return;
    }
    // The system may end the program right at the attempt.
    println!("trying");
    let worked = match attempt.as_str() {
        "write" => fs::write(&file, "x").is_ok(),
        "delete" => fs::remove_file(&file).is_ok(),
        "start" => Command::new(std::env::current_exe().unwrap_or_default()).spawn().is_ok(),
        _ => panic!("unknown attempt"),
    };
    println!("{}", if worked { "worked" } else { "denied" });
}

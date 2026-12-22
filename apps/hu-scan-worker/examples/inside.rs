//! Enters the sandbox and tries to do harm. Prints what worked.

use std::fs;
use std::process::Command;

fn main() {
    let target = std::env::args().nth(1).unwrap_or_default();
    let existing = std::env::args().nth(2).unwrap_or_default();
    if let Err(error) = hu_scan_worker::sandbox::enter() {
        println!("no sandbox: {error}");
        return;
    }
    if fs::write(&target, "x").is_ok() && fs::metadata(&target).is_ok_and(|m| m.len() > 0) {
        println!("wrote a file");
    }
    if fs::write(&existing, "changed").is_ok() {
        println!("changed a file");
    }
    if fs::remove_file(&existing).is_ok() {
        println!("deleted a file");
    }
    let program = std::env::current_exe().unwrap_or_default();
    if Command::new(program).spawn().is_ok() {
        println!("started a program");
    }
    println!("finished");
}

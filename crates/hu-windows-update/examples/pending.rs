//! Lists what Windows Update offers this PC. Changes nothing.
//!
//! `cargo run -p hu-windows-update --example pending`

use std::process::ExitCode;

use hu_windows_update::{left_to_windows, this_pc};

fn main() -> ExitCode {
    let windows = this_pc();
    match windows.hold() {
        Ok(hold) => println!("Hold: {hold:?}"),
        Err(problem) => {
            eprintln!("The settings can't be read: {problem}");
            return ExitCode::FAILURE;
        }
    }
    match windows.pending() {
        Ok(updates) => {
            println!("{} update(s) offered", updates.len());
            for update in updates {
                println!(
                    "- {} | driver {} | {} bytes | automatic {} | optional {} | left: {:?}",
                    update.title,
                    !update.software,
                    update.bytes,
                    update.automatic,
                    update.optional,
                    left_to_windows(&update),
                );
            }
        }
        // A machine that can't reach Windows Update says so. That is an answer.
        Err(problem) => println!("Windows Update didn't answer: {problem}"),
    }
    ExitCode::SUCCESS
}

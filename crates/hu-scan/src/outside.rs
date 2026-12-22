//! Running other programs.

use std::io;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Keeps a console window from flashing up.
#[cfg(windows)]
pub(crate) fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn no_window(_: &mut Command) {}

/// Runs a program to its end. `None` if `stop` was set first.
pub(crate) fn run(command: &mut Command, stop: &AtomicBool) -> io::Result<Option<Output>> {
    no_window(command);
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    // Reads on its own thread, or a full pipe would stall the program.
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        if let Some(stdout) = &mut stdout {
            io::Read::read_to_end(stdout, &mut all)?;
        }
        Ok::<_, io::Error>(all)
    });
    loop {
        if stop.load(Ordering::Relaxed) {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            let stdout = reader.join().map_err(|_| io::Error::other("reading failed"))??;
            return Ok(Some(Output { status, stdout, stderr: Vec::new() }));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

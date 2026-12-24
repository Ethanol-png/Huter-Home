//! Restarts that nobody asked for, from Windows' own System log. It only reads.
//!
//! Windows writes event 41 of Kernel-Power when it starts after a shutdown that
//! wasn't a clean one, and event 1001 of WER-SystemErrorReporting after a blue
//! screen.

use serde::Serialize;

use crate::probe::{Probe, Read};

/// How far back to look.
pub const DAYS: u32 = 30;
/// More than this many are shown as "at least".
pub const MOST: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "pc/"))]
pub struct Crashes {
    pub unexpected_restarts: u32,
    pub blue_screens: u32,
}

fn filter(provider: &str, id: u32) -> String {
    let milliseconds = u64::from(DAYS) * 24 * 60 * 60 * 1000;
    format!(
        "*[System[Provider[@Name='{provider}'] and (EventID={id}) and \
         TimeCreated[timediff(@SystemTime) <= {milliseconds}]]]"
    )
}

/// An error means the log couldn't be read, which is not the same as no crashes.
pub fn read(probe: &dyn Probe) -> Read<Crashes> {
    let count = |provider, id| -> Read<u32> {
        let found = probe.events("System", &filter(provider, id), MOST)?;
        Ok(u32::try_from(found.len()).unwrap_or(u32::MAX))
    };
    Ok(Crashes {
        unexpected_restarts: count("Microsoft-Windows-Kernel-Power", 41)?,
        blue_screens: count("Microsoft-Windows-WER-SystemErrorReporting", 1001)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::ReadError;
    use crate::probe::fake::Fake;

    #[test]
    fn a_log_that_cant_be_read_is_not_no_crashes() {
        let pc = Fake::default().log("System", Err(ReadError::Denied));
        assert!(read(&pc).is_err());
    }

    #[test]
    fn an_empty_log_is_no_crashes() {
        let pc = Fake::default().log("System", Ok(Vec::new()));
        let found = read(&pc).expect("the log reads");
        assert_eq!(found, Crashes { unexpected_restarts: 0, blue_screens: 0 });
    }
}

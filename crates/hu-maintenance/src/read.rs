//! Makes sense of what Windows' tools answer. Plain functions, so that they are
//! tested on every system.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::PathBuf;

use time::{Date, Month, Time, UtcOffset};

use crate::FileCheck;

/// How `Repair-WindowsImage` says the store Windows repairs itself from is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Store {
    Healthy,
    Repairable,
    NonRepairable,
}

pub(crate) fn store(output: &str) -> Option<Store> {
    match output.lines().map(str::trim).rfind(|line| !line.is_empty())? {
        "Healthy" => Some(Store::Healthy),
        "Repairable" => Some(Store::Repairable),
        "NonRepairable" => Some(Store::NonRepairable),
        _ => None,
    }
}

/// What System File Checker did, from the lines it marks `[SR]` in Windows'
/// servicing log. The log is in English on every PC.
pub(crate) fn system_files(log: &str) -> FileCheck {
    let (mut checked, mut repaired) = (false, false);
    for line in log.lines().filter(|line| line.contains("[SR]")) {
        if line.contains("Cannot repair member file")
            || line.contains("Could not reproject corrupted file")
        {
            return FileCheck::Damaged;
        }
        repaired |= line.contains("Repairing corrupted file") || line.contains("Repaired file");
        checked |= line.contains("Verify complete");
    }
    match (checked, repaired) {
        (_, true) => FileCheck::Repaired,
        (true, false) => FileCheck::Intact,
        (false, false) => FileCheck::Unknown,
    }
}

/// The store and the system files together. Damage counts first, then whatever
/// couldn't be read.
pub(crate) fn combined(store: FileCheck, files: FileCheck) -> FileCheck {
    use FileCheck::{Damaged, Intact, Repaired, Unknown};
    [Damaged, Unknown, Repaired]
        .into_iter()
        .find(|found| store == *found || files == *found)
        .unwrap_or(Intact)
}

/// Where a log that only grows ended, to read what is written after.
pub(crate) struct Mark {
    path: PathBuf,
    start: Vec<u8>,
    length: u64,
}

/// The first bytes of a log, which tell one log from the next.
fn start_of(file: &File) -> io::Result<Vec<u8>> {
    let mut start = Vec::new();
    file.take(128).read_to_end(&mut start)?;
    Ok(start)
}

impl Mark {
    pub(crate) fn new(path: PathBuf) -> io::Result<Self> {
        let (start, length) = match File::open(&path) {
            Ok(file) => (start_of(&file)?, file.metadata()?.len()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Vec::new(), 0),
            Err(error) => return Err(error),
        };
        Ok(Self { path, start, length })
    }

    /// What was added since. `None` if another file has taken its place, as
    /// Windows does with a log that got big, so that part may be missing.
    pub(crate) fn since(&self) -> io::Result<Option<String>> {
        let mut file = File::open(&self.path)?;
        let replaced =
            file.metadata()?.len() < self.length || !start_of(&file)?.starts_with(&self.start);
        if replaced {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(self.length))?;
        let mut added = Vec::new();
        file.read_to_end(&mut added)?;
        Ok(Some(String::from_utf8_lossy(&added).into_owned()))
    }
}

/// A time as WMI writes it, such as `20261222101500.000000+060`, in seconds
/// since 1970. The last part is how many minutes the clock is ahead of UTC.
pub(crate) fn wmi_time(text: &str) -> Option<i64> {
    let digits = |from: usize, length: usize| text.get(from..from + length)?.parse::<u16>().ok();
    let date = Date::from_calendar_date(
        i32::from(digits(0, 4)?),
        Month::try_from(u8::try_from(digits(4, 2)?).ok()?).ok()?,
        u8::try_from(digits(6, 2)?).ok()?,
    )
    .ok()?;
    let small = |from| u8::try_from(digits(from, 2)?).ok();
    let time = Time::from_hms(small(8)?, small(10)?, small(12)?).ok()?;
    let sign = match text.get(21..22)? {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let minutes = sign * i32::from(digits(22, 3)?);
    let offset = UtcOffset::from_whole_seconds(minutes.checked_mul(60)?).ok()?;
    Some(date.with_time(time).assume_offset(offset).unix_timestamp())
}

/// Why Windows didn't make a restore point, in words for the person. `code` is
/// Windows' error number, which the method returns or WMI raises.
pub(crate) fn no_restore_point(code: u32) -> &'static str {
    // "The service can't be started, because it is disabled", as a Windows
    // error and as an HRESULT. It is what a PC with System Protection off says.
    const SERVICE_DISABLED: [u32; 2] = [1058, 0x8007_0422];
    if SERVICE_DISABLED.contains(&code) {
        "System Protection is off for the Windows drive, or a Windows service it needs is \
         switched off. To turn it on, search Windows for \"Create a restore point\", pick the \
         Windows drive, then Configure."
    } else {
        "Windows couldn't make a restore point. Search Windows for \"Create a restore point\" \
         to check that System Protection is on for the Windows drive, restart the PC and try \
         again."
    }
}

/// How far DISM is, from 0 to 1, from the last bar it drew, such as
/// `[=====          25.0%          ]`.
pub(crate) fn percent(output: &str) -> Option<f64> {
    let before = &output[..output.rfind('%')?];
    let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |at| at + 1);
    let percent: f64 = before.get(start..)?.parse().ok()?;
    (0.0..=100.0).contains(&percent).then_some(percent / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_point_that_fails_is_explained_without_its_number() {
        for code in [1058, 0x8007_0422] {
            assert!(no_restore_point(code).starts_with("System Protection is off"), "{code}");
        }
        for code in [0, 5, 1058, 0x8004_1001, 0x8007_0422] {
            let words = no_restore_point(code);
            assert!(words.contains("Create a restore point"), "{words}");
            assert!(!words.contains("0x") && !words.contains("code"), "{words}");
        }
    }

    #[test]
    fn wmi_times_keep_their_offset() {
        let utc = wmi_time("20261222101500.000000+000").unwrap();
        assert_eq!(wmi_time("20261222111500.000000+060"), Some(utc));
        assert_eq!(wmi_time("20261222051500.000000-300"), Some(utc));
        assert_eq!(wmi_time("19700101000000.000000+000"), Some(0));
        for broken in ["", "2026", "20261322101500.000000+000", "20261222101500.000000 000"] {
            assert_eq!(wmi_time(broken), None, "{broken}");
        }
    }

    #[test]
    fn the_store_is_only_read_from_words_it_knows() {
        assert_eq!(store("\r\nHealthy\r\n"), Some(Store::Healthy));
        assert_eq!(store("Repairable\n\n"), Some(Store::Repairable));
        assert_eq!(store("NonRepairable"), Some(Store::NonRepairable));
        assert_eq!(store(""), None);
        assert_eq!(store("Healthy\nAccess is denied."), None);
    }

    #[test]
    fn what_system_file_checker_did_is_read_from_its_log_lines() {
        let line = |text: &str| format!("2026-12-23 10:00:00, Info  CSI  00000009 [SR] {text}\r\n");
        let checked = line("Verifying 100 components") + &line("Verify complete");
        assert_eq!(system_files(&checked), FileCheck::Intact);
        let repaired = line("Repairing corrupted file \"a.dll\" from store") + &checked;
        assert_eq!(system_files(&repaired), FileCheck::Repaired);
        let broken = repaired + &line("Cannot repair member file \"b.dll\"") + &checked;
        assert_eq!(system_files(&broken), FileCheck::Damaged);
        // Neither other programs' lines nor a run that never got going count.
        assert_eq!(system_files("Info CBS Verify complete"), FileCheck::Unknown);
        assert_eq!(system_files(&line("Verifying 100 components")), FileCheck::Unknown);
        assert_eq!(system_files(""), FileCheck::Unknown);
    }

    #[test]
    fn damage_counts_first_and_then_what_could_not_be_read() {
        use FileCheck::{Damaged, Intact, Repaired, Unknown};
        assert_eq!(combined(Intact, Intact), Intact);
        assert_eq!(combined(Repaired, Intact), Repaired);
        assert_eq!(combined(Repaired, Unknown), Unknown);
        assert_eq!(combined(Damaged, Unknown), Damaged);
        assert_eq!(combined(Intact, Damaged), Damaged);
    }

    #[test]
    fn only_what_a_log_gained_is_read_and_a_new_log_is_not_guessed_at() {
        let folder = tempfile::TempDir::new().unwrap();
        let path = folder.path().join("CBS.log");
        let missing = Mark::new(path.clone()).unwrap();
        std::fs::write(&path, "first day\n").unwrap();
        assert_eq!(missing.since().unwrap().as_deref(), Some("first day\n"));
        let mark = Mark::new(path.clone()).unwrap();
        assert_eq!(mark.since().unwrap().as_deref(), Some(""));
        std::fs::write(&path, "first day\nmore\n").unwrap();
        assert_eq!(mark.since().unwrap().as_deref(), Some("more\n"));
        std::fs::write(&path, "next day, a longer log\n").unwrap();
        assert_eq!(mark.since().unwrap(), None);
        std::fs::write(&path, "x").unwrap();
        assert_eq!(mark.since().unwrap(), None);
    }

    #[test]
    fn progress_is_read_from_the_last_bar() {
        assert_eq!(percent("Image Version: 10.0.26100.1\n"), None);
        assert_eq!(percent("[== 3.8%  ]\r[======   25.0%   ]"), Some(0.25));
        assert_eq!(percent("[=====100.0%=====]"), Some(1.0));
        assert_eq!(percent("%"), None);
        assert_eq!(percent("900%"), None);
    }
}

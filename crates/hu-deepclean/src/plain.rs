//! Windows often says why something failed as a number only. A person can do
//! nothing with that, so such a reason gives way to what they can do about it.

use crate::{Phase, StepId};

/// Where the words for a failed change go on to quote the error. What comes
/// before is Hüter's own, such as that the change is in the undo history.
const QUOTES: [&str; 2] = ["The reason given was:", "Details:"];

/// `reason` as it is, unless it has an error number in it.
pub(crate) fn reason(step: StepId, phase: Phase, reason: String) -> String {
    if !has_error_number(&reason) {
        return reason;
    }
    let advice = match phase {
        Phase::Find => looking(step),
        Phase::Apply => doing(step),
    };
    match QUOTES.iter().find_map(|quote| reason.split_once(quote)) {
        Some((ours, _)) => format!("{} {advice}", ours.trim_end()),
        None => advice.to_owned(),
    }
}

/// As Windows, its tools and Rust write them.
fn has_error_number(reason: &str) -> bool {
    let marks = ["HRESULT", "(os error ", "(code ", "its code is "];
    marks.iter().any(|mark| reason.contains(mark))
        || reason.match_indices("0x").any(|(at, _)| {
            reason[at + 2..].chars().take_while(char::is_ascii_hexdigit).count() >= 4
        })
}

fn looking(step: StepId) -> &'static str {
    match step {
        StepId::WindowsUpdates | StepId::Drivers => {
            "Windows Update didn't answer. Check that this PC is connected to the internet, \
             then scan again."
        }
        StepId::Updates => {
            "Windows didn't say which apps have updates. Check that this PC is connected to \
             the internet, then scan again."
        }
        _ => "Windows didn't answer, so this wasn't looked at. Restart the PC and scan again.",
    }
}

fn doing(step: StepId) -> &'static str {
    match step {
        StepId::RestorePoint => {
            "Windows couldn't make a restore point. Search Windows for \"Create a restore \
             point\" and check that System Protection is on for the Windows drive."
        }
        StepId::Threats => {
            "Windows didn't let Hüter move this file. Scan it with Microsoft Defender in \
             Windows Security."
        }
        StepId::Fixes | StepId::Startup => {
            "Windows didn't let Hüter change this. Restart the PC and try again, or change it \
             in Windows' own settings."
        }
        StepId::Junk | StepId::BrowserData | StepId::Leftovers => {
            "Windows didn't let Hüter move these files. Close other apps, check that the drive \
             has free space and scan again."
        }
        StepId::RecycleBin => {
            "Windows couldn't empty the recycle bin. You can empty it from the desktop."
        }
        StepId::Windows | StepId::WindowsFiles => {
            "Windows' own tool stopped with an error. Restart the PC and try again."
        }
        StepId::Updates => {
            "The app wasn't updated. Check that this PC is connected to the internet and close \
             the app, then try again, or update it from inside the app."
        }
        StepId::WindowsUpdates | StepId::Drivers => {
            "Windows Update couldn't install this. Check that this PC is connected to the \
             internet and try again, or use Windows Update in Settings."
        }
        StepId::Drives => {
            "Windows couldn't tidy the drives. Restart the PC and try again, or search Windows \
             for \"Defragment and optimise drives\"."
        }
        StepId::Health => "The checks didn't run. Open the overview to check again.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_numbers_are_recognised_however_they_are_written() {
        for raw in [
            "HRESULT Call failed with: 0x80070422",
            "Windows Update said no (0x80240438)",
            "the download didn't work (0x80072ee7)",
            "Access is denied. (os error 5)",
            "The DISM log file can be found at C:\\Windows\\Logs\\DISM\\dism.log (code 1726)",
            "the app's own installer gave up (its code is 1603)",
        ] {
            for step in StepId::ALL {
                for phase in [Phase::Find, Phase::Apply] {
                    let plain = reason(step, phase, raw.to_owned());
                    assert!(!has_error_number(&plain), "{plain}");
                }
            }
        }
    }

    #[test]
    fn what_is_already_in_words_stays_as_it_is() {
        for words in [
            "It is in use. Close the app that uses it, then try again.",
            "Windows kept the old setting",
            "The app is 10x faster",
            "Found C:\\Users\\sam\\0x1.tmp",
        ] {
            assert_eq!(reason(StepId::Fixes, Phase::Apply, words.to_owned()), words);
        }
    }
}

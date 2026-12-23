//! The rules about which updates Hüter may install. Used for the list and again
//! by the service, on what it finds itself.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::Candidate;

/// Why an update is left to Windows Update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    Driver,
    NewVersion,
    /// Only the person can accept a licence.
    Licence,
    Question,
}

impl Left {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Driver => "it is a driver, which Hüter lists separately",
            Self::NewVersion => "it is a new version of Windows",
            Self::Licence => "it has a licence that you have to accept",
            Self::Question => "its installer asks questions",
        }
    }
}

/// `None` if Hüter may install it.
pub fn left_to_windows(update: &Candidate) -> Option<Left> {
    if !update.software {
        Some(Left::Driver)
    } else if update.upgrade {
        Some(Left::NewVersion)
    } else if update.licence_waiting {
        Some(Left::Licence)
    } else if update.asks_questions {
        Some(Left::Question)
    } else {
        None
    }
}

/// Whether Windows' pause setting, as it is written in the registry, is still
/// running at `now`. A value that can't be read counts as paused, so that Hüter
/// never installs against a pause it doesn't understand.
pub fn paused_until(value: &str, now: OffsetDateTime) -> bool {
    let value = value.trim();
    !value.is_empty() && OffsetDateTime::parse(value, &Rfc3339).map_or(true, |until| until > now)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn a_pause_lasts_until_its_date() {
        let now = datetime!(2026-12-23 12:00 UTC);
        assert!(paused_until("2026-12-30T08:00:00Z", now));
        assert!(!paused_until("2026-12-01T08:00:00Z", now));
        assert!(!paused_until("", now));
        assert!(paused_until("next week", now));
    }
}

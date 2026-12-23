//! The history of tests, kept on this PC, and the person's answer to M-Lab's
//! terms.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::Measured;

/// M-Lab asks people not to run more tests than this.
const PER_DAY: usize = 40;
const KEEP: usize = 500;

/// The person was told that M-Lab publishes the results together with their IP
/// address, and said yes. Only [`Results::agree`] makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed(());

/// What the person pays for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Plan {
    pub download_mbps: f64,
    pub upload_mbps: f64,
}

/// How often to test without being asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Every {
    Day,
    Week,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Speed {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "bindings", ts(type = "string"))]
    pub at: OffsetDateTime,
    #[serde(flatten)]
    pub measured: Measured,
}

#[derive(Debug, thiserror::Error)]
pub enum ResultError {
    #[error("the test results couldn't be read or saved: {0}")]
    File(#[from] io::Error),
    #[error("the saved test results are damaged: {0}")]
    Damaged(#[from] serde_json::Error),
    #[error("that isn't a speed")]
    NotASpeed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Results {
    #[serde(with = "time::serde::rfc3339::option")]
    agreed_at: Option<OffsetDateTime>,
    plan: Option<Plan>,
    every: Option<Every>,
    speeds: Vec<Speed>,
}

impl Results {
    pub fn load(path: &Path) -> Result<Self, ResultError> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ResultError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, path)?;
        Ok(())
    }

    /// Call this only when the person has read the terms and said yes.
    pub fn agree(&mut self, now: OffsetDateTime) -> Agreed {
        self.agreed_at.get_or_insert(now);
        Agreed(())
    }

    pub fn agreed(&self) -> Option<Agreed> {
        self.agreed_at.map(|_| Agreed(()))
    }

    pub fn take_back(&mut self) {
        self.agreed_at = None;
        self.every = None;
    }

    pub fn every(&self) -> Option<Every> {
        self.every
    }

    /// Scheduled tests are off until the person, who has said yes to M-Lab,
    /// switches them on.
    pub fn set_every(&mut self, every: Option<Every>) {
        self.every = every.filter(|_| self.agreed_at.is_some());
    }

    /// The person's yes, if a scheduled test should run now.
    pub fn due(&self, now: OffsetDateTime) -> Option<Agreed> {
        let wait = match self.every? {
            Every::Day => Duration::DAY,
            Every::Week => Duration::WEEK,
        };
        let waited = self.speeds.last().is_none_or(|last| now - last.at >= wait);
        (waited && !self.enough_for_today(now)).then(|| self.agreed()).flatten()
    }

    pub fn plan(&self) -> Option<Plan> {
        self.plan
    }

    pub fn set_plan(&mut self, plan: Option<Plan>) -> Result<(), ResultError> {
        let sensible = |mbps: f64| mbps > 0.0 && mbps <= 100_000.0;
        if plan.is_some_and(|p| !sensible(p.download_mbps) || !sensible(p.upload_mbps)) {
            return Err(ResultError::NotASpeed);
        }
        self.plan = plan;
        Ok(())
    }

    /// Whether today's share of tests is used up.
    pub fn enough_for_today(&self, now: OffsetDateTime) -> bool {
        self.speeds.iter().filter(|s| now - s.at < Duration::DAY).count() >= PER_DAY
    }

    pub fn add(&mut self, measured: Measured, now: OffsetDateTime) {
        self.speeds.push(Speed { at: now, measured });
        let extra = self.speeds.len().saturating_sub(KEEP);
        self.speeds.drain(..extra);
    }

    /// Oldest first.
    pub fn speeds(&self) -> &[Speed] {
        &self.speeds
    }

    pub fn forget(&mut self) {
        self.speeds.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delay, Grade};

    fn measured() -> Measured {
        Measured {
            place: "Hamburg, DE".to_owned(),
            download_mbps: 93.5,
            upload_mbps: 38.0,
            delay: Delay { ms: 12.0, jitter_ms: 1.0 },
            busy_download_ms: Some(80.0),
            busy_upload_ms: None,
            grade: Some(Grade::C),
            sent_again: Some(0.1),
        }
    }

    #[test]
    fn nothing_is_agreed_until_the_person_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/speeds.json");
        let mut results = Results::load(&path).unwrap();
        assert_eq!(results.agreed(), None);
        let now = OffsetDateTime::now_utc();
        results.agree(now);
        results.set_plan(Some(Plan { download_mbps: 100.0, upload_mbps: 40.0 })).unwrap();
        results.add(measured(), now);
        results.save(&path).unwrap();
        let mut again = Results::load(&path).unwrap();
        assert_eq!(again, results);
        assert!(again.agreed().is_some());
        again.take_back();
        assert_eq!(again.agreed(), None);
    }

    #[test]
    fn holds_to_the_daily_limit_and_a_sensible_length() {
        let mut results = Results::default();
        let now = OffsetDateTime::now_utc();
        for _ in 0..PER_DAY {
            assert!(!results.enough_for_today(now));
            results.add(measured(), now);
        }
        assert!(results.enough_for_today(now));
        assert!(!results.enough_for_today(now + Duration::DAY));
        for _ in 0..KEEP {
            results.add(measured(), now);
        }
        assert_eq!(results.speeds().len(), KEEP);
    }

    #[test]
    fn a_plan_has_to_be_a_speed() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let plan = Plan { download_mbps: bad, upload_mbps: 1.0 };
            assert!(Results::default().set_plan(Some(plan)).is_err(), "{bad}");
        }
    }

    #[test]
    fn scheduled_tests_need_a_yes_and_wait_their_turn() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(100);
        let mut results = Results::default();
        results.set_every(Some(Every::Day));
        assert_eq!((results.every(), results.due(now)), (None, None));
        results.agree(now);
        assert_eq!(results.due(now), None, "off until switched on");
        results.set_every(Some(Every::Day));
        assert!(results.due(now).is_some());
        results.add(measured(), now);
        assert_eq!(results.due(now + Duration::hours(23)), None);
        assert!(results.due(now + Duration::DAY).is_some());
        results.set_every(Some(Every::Week));
        assert_eq!(results.due(now + Duration::DAY), None);
        assert!(results.due(now + Duration::WEEK).is_some());
        results.take_back();
        assert_eq!((results.every(), results.due(now + Duration::WEEK)), (None, None));
    }
}

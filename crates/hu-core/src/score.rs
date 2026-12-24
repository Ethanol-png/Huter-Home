use serde::{Deserialize, Serialize};

use crate::{Area, Finding, Status};

/// Points an area loses for each finding.
const ATTENTION_COST: u32 = 16;
const URGENT_COST: u32 = 50;
/// One urgent finding keeps the overall score at or below this, however good
/// everything else is.
pub const URGENT_CAP: u8 = 49;

/// The headline on the dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub enum Verdict {
    /// No check has reached a conclusion yet.
    NotChecked,
    /// Some results are in, but not enough to say the home is protected.
    Partial,
    /// Protection was checked and nothing is urgent.
    Protected,
    /// At least one urgent finding.
    NeedsYou,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Counts {
    pub good: u32,
    pub info: u32,
    pub unknown: u32,
    pub attention: u32,
    pub urgent: u32,
}

impl Counts {
    fn add(&mut self, status: Status) {
        match status {
            Status::Good => self.good += 1,
            Status::Info => self.info += 1,
            Status::Unknown => self.unknown += 1,
            Status::Attention => self.attention += 1,
            Status::Urgent => self.urgent += 1,
        }
    }

    /// Results that say something about safety. Information alone doesn't.
    const fn scored(&self) -> u32 {
        self.good + self.attention + self.urgent
    }

    pub const fn to_fix(&self) -> u32 {
        self.attention + self.urgent
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct AreaScore {
    pub area: Area,
    /// `None` until something in this area has been checked.
    pub score: Option<u8>,
    pub counts: Counts,
}

/// Everything the top of the dashboard shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(schemars::JsonSchema, ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export))]
pub struct Overview {
    /// `None` until something has been checked. The app never shows a number
    /// it can't explain.
    pub score: Option<u8>,
    pub verdict: Verdict,
    pub counts: Counts,
    pub areas: Vec<AreaScore>,
    /// Ids of up to three findings to deal with first.
    pub top: Vec<String>,
}

impl Overview {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let mut counts = Counts::default();
        for finding in findings {
            counts.add(finding.status);
        }

        let areas: Vec<AreaScore> =
            Area::ALL.iter().map(|&area| score_area(area, findings)).collect();

        // Areas nobody has checked are left out of the average instead of
        // counting as either perfect or zero.
        let (sum, weights) = areas
            .iter()
            .filter_map(|a| a.score.map(|s| (u32::from(s) * a.area.weight(), a.area.weight())))
            .fold((0, 0), |(s, w), (score, weight)| (s + score, w + weight));
        let score = (weights > 0).then(|| {
            let average = u8::try_from(sum / weights).unwrap_or(100);
            if counts.urgent > 0 { average.min(URGENT_CAP) } else { average }
        });

        let protection_checked =
            areas.iter().any(|a| a.area == Area::Protection && a.counts.scored() > 0);
        let verdict = if counts.urgent > 0 {
            Verdict::NeedsYou
        } else if score.is_none() {
            Verdict::NotChecked
        } else if protection_checked && protection_is_complete(&areas) {
            Verdict::Protected
        } else {
            Verdict::Partial
        };

        let mut to_fix: Vec<&Finding> =
            findings.iter().filter(|f| f.status.needs_action()).collect();
        // Stable sort: equal findings keep the order the checks ran in.
        to_fix.sort_by_key(|f| std::cmp::Reverse((f.status, f.area.weight())));
        let top = to_fix.iter().take(3).map(|f| f.id.clone()).collect();

        Self { score, verdict, counts, areas, top }
    }
}

/// "Your home is protected" needs every protection check to have an answer.
fn protection_is_complete(areas: &[AreaScore]) -> bool {
    areas.iter().filter(|a| a.area == Area::Protection).all(|a| a.counts.unknown == 0)
}

fn score_area(area: Area, findings: &[Finding]) -> AreaScore {
    let mut counts = Counts::default();
    for finding in findings.iter().filter(|f| f.area == area) {
        counts.add(finding.status);
    }
    let score = (counts.scored() > 0).then(|| {
        let cost = counts
            .attention
            .saturating_mul(ATTENTION_COST)
            .saturating_add(counts.urgent.saturating_mul(URGENT_COST));
        u8::try_from(100u32.saturating_sub(cost)).unwrap_or(0)
    });
    AreaScore { area, score, counts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Module;
    use proptest::prelude::*;

    fn finding(id: &str, area: Area, status: Status) -> Finding {
        Finding::new(id, Module::Protect, area, status, "x")
    }

    fn all_good() -> Vec<Finding> {
        Area::ALL.iter().map(|&a| finding(&format!("{a:?}"), a, Status::Good)).collect()
    }

    #[test]
    fn nothing_checked_gives_no_number() {
        let overview = Overview::from_findings(&[]);
        assert_eq!(overview.score, None);
        assert_eq!(overview.verdict, Verdict::NotChecked);
    }

    #[test]
    fn unknown_results_never_look_protected() {
        let only_unknown = [finding("a", Area::Protection, Status::Unknown)];
        let overview = Overview::from_findings(&only_unknown);
        assert_eq!((overview.score, overview.verdict), (None, Verdict::NotChecked));

        let mut findings = all_good();
        findings.push(finding("defender", Area::Protection, Status::Unknown));
        assert_eq!(Overview::from_findings(&findings).verdict, Verdict::Partial);
    }

    #[test]
    fn a_healthy_network_alone_is_not_a_protected_home() {
        let overview = Overview::from_findings(&[finding("n", Area::Network, Status::Good)]);
        assert_eq!((overview.score, overview.verdict), (Some(100), Verdict::Partial));
    }

    #[test]
    fn two_small_things_match_the_dashboard_design() {
        let mut findings = all_good();
        findings.push(finding("ransomware", Area::Protection, Status::Attention));
        findings.push(finding("apps", Area::Updates, Status::Attention));
        let overview = Overview::from_findings(&findings);
        assert_eq!((overview.score, overview.verdict), (Some(92), Verdict::Protected));
        assert_eq!(overview.top, ["ransomware", "apps"]);
    }

    #[test]
    fn urgent_comes_first_in_the_top_three() {
        let findings = [
            finding("a", Area::Protection, Status::Attention),
            finding("b", Area::Backups, Status::Urgent),
            finding("c", Area::Updates, Status::Attention),
            finding("d", Area::Privacy, Status::Attention),
        ];
        assert_eq!(Overview::from_findings(&findings).top, ["b", "a", "c"]);
    }

    fn any_status() -> impl Strategy<Value = Status> {
        prop_oneof![
            Just(Status::Good),
            Just(Status::Info),
            Just(Status::Unknown),
            Just(Status::Attention),
            Just(Status::Urgent),
        ]
    }

    proptest! {
        #[test]
        fn one_urgent_finding_always_caps_the_score(
            statuses in proptest::collection::vec((0usize..6, any_status()), 0..200),
        ) {
            let findings: Vec<Finding> = statuses
                .iter()
                .enumerate()
                .map(|(i, &(area, status))| finding(&i.to_string(), Area::ALL[area], status))
                .collect();
            let overview = Overview::from_findings(&findings);
            if let Some(score) = overview.score {
                prop_assert!(score <= 100);
            }
            if statuses.iter().any(|&(_, s)| s == Status::Urgent) {
                prop_assert!(overview.score.is_some_and(|s| s <= URGENT_CAP));
                prop_assert_eq!(overview.verdict, Verdict::NeedsYou);
            }
        }

        #[test]
        fn a_new_problem_never_raises_the_score(
            areas in proptest::collection::vec(0usize..6, 0..20),
            problem in 0usize..6,
        ) {
            let mut findings = all_good();
            findings.extend(areas.iter().map(|&a| finding("x", Area::ALL[a], Status::Attention)));
            let before = Overview::from_findings(&findings).score;
            findings.push(finding("new", Area::ALL[problem], Status::Attention));
            prop_assert!(Overview::from_findings(&findings).score <= before);
        }
    }
}

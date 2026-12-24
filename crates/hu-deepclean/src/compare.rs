//! What the checks said before the changes and after, for the report. The score
//! alone can hide what changed: anything urgent holds it at
//! [`hu_core::URGENT_CAP`] or below.

use hu_core::{Finding, Overview, Status, TextRef};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    pub score_before: Option<u8>,
    /// How many checks said that something needs fixing.
    pub to_fix_before: u32,
    /// `None` if the checks didn't run again, such as after Stop.
    pub after: Option<After>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct After {
    pub score: Option<u8>,
    pub to_fix: u32,
    /// Needed fixing before and couldn't be read now. Nobody knows if they are
    /// fixed.
    pub unread: u32,
    /// What is urgent still.
    pub urgent: Vec<TextRef>,
}

/// `after` is empty if the checks didn't run again.
pub fn compare(before: &[Finding], after: &[Finding]) -> Compared {
    let first = Overview::from_findings(before);
    let after = (!after.is_empty()).then(|| {
        let now = Overview::from_findings(after);
        let unread = before
            .iter()
            .filter(|finding| finding.status.needs_action())
            .filter(|finding| {
                !after.iter().any(|now| now.id == finding.id && now.status.is_known())
            })
            .count();
        After {
            score: now.score,
            to_fix: now.counts.to_fix(),
            unread: u32::try_from(unread).unwrap_or(u32::MAX),
            urgent: after
                .iter()
                .filter(|finding| finding.status == Status::Urgent)
                .map(|finding| finding.text.clone())
                .collect(),
        }
    });
    Compared { score_before: first.score, to_fix_before: first.counts.to_fix(), after }
}

use hu_core::TextRef;
use serde::{Deserialize, Serialize};

/// Why a change wasn't made. The words for each are in `docs/copy/en/fix.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Problem {
    /// The request itself makes no sense. Nothing was looked at.
    #[error("that isn't something Hüter can do: {detail}")]
    BadRequest { detail: String },
    /// The caller isn't allowed to ask for this.
    #[error("this account isn't allowed to change that")]
    NotAllowed,
    /// The person said no to Windows' question, or didn't answer.
    #[error("the change wasn't approved")]
    NotApproved,
    /// It needs the service, and the service isn't there.
    #[error("the Hüter service isn't running")]
    NoService,
    #[error("this version of Windows doesn't have that setting")]
    Unsupported,
    /// A school, employer or policy sets this. Hüter doesn't fight it.
    #[error("this setting is managed by an organisation or a policy")]
    Managed,
    /// Windows said yes, and the setting is still what it was.
    #[error("Windows kept the old setting")]
    DidNotStick,
    /// Someone changed the setting after Hüter did. Going back would undo their
    /// change too.
    #[error("the setting was changed again since then")]
    ChangedSince,
    /// The way back was used, or has run out.
    #[error("this can't be undone any more")]
    TooLate,
    /// Another change is being made, and only one is made at a time.
    #[error("Hüter is still busy with another change")]
    Busy,
    /// Something changed and couldn't be put back. The change is in the undo
    /// history.
    #[error("only part of this was changed: {detail}")]
    HalfDone { detail: String },
    #[error("it didn't work: {detail}")]
    Failed { detail: String },
}

impl Problem {
    pub fn bad_request(detail: impl ToString) -> Self {
        Self::BadRequest { detail: detail.to_string() }
    }

    pub fn failed(detail: impl ToString) -> Self {
        Self::Failed { detail: detail.to_string() }
    }

    /// The words to show.
    pub fn text(&self) -> TextRef {
        let id = match self {
            Self::BadRequest { .. } => "fix.problem.bad-request",
            Self::NotAllowed => "fix.problem.not-allowed",
            Self::NotApproved => "fix.problem.not-approved",
            Self::NoService => "fix.problem.no-service",
            Self::Unsupported => "fix.problem.unsupported",
            Self::Managed => "fix.problem.managed",
            Self::DidNotStick => "fix.problem.did-not-stick",
            Self::ChangedSince => "fix.problem.changed-since",
            Self::TooLate => "fix.problem.too-late",
            Self::Busy => "fix.problem.busy",
            Self::HalfDone { .. } => "fix.problem.half-done",
            Self::Failed { .. } => "fix.problem.failed",
        };
        match self {
            Self::BadRequest { detail } | Self::HalfDone { detail } | Self::Failed { detail } => {
                TextRef::new(id).with("detail", detail)
            }
            _ => TextRef::new(id),
        }
    }
}

use std::fmt;

use hu_core::UndoRecord;
use hu_fix::Problem;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Raised when a message changes in a way that an older app or service would
/// misread.
pub const VERSION: u32 = 1;

/// Everything the service can be asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
    Status,
    /// Make a change from the service's own list.
    Apply {
        action: String,
        params: Value,
        /// The id of the finding it fixes, or empty.
        finding: String,
    },
    Undo {
        change: String,
        /// Also if the setting was changed again in the meantime.
        anyway: bool,
    },
    /// Puts several back in the order given, so that an administrator is asked
    /// once for all of them.
    UndoMany {
        changes: Vec<String>,
        /// As in `Undo`.
        anyway: bool,
    },
    /// The changes the service made, newest first.
    History,
    /// Read something that needs administrator rights to read.
    Look {
        name: String,
        params: Value,
    },
    /// Sent by the administrator's side of Windows' prompt.
    Approve {
        ticket: Ticket,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Reply {
    Status(Status),
    /// Windows has to ask an administrator first. The connection stays open, and
    /// another reply follows.
    NeedsApproval(Ticket),
    /// The administrator said yes, and the work starts. Another reply follows.
    Approved,
    /// How far the work is, from 0 to 1, or `None` if nobody can tell. Comes every
    /// now and then while it goes on, so that silence means trouble.
    Progress(Option<f64>),
    /// `None` if there was nothing to change.
    Applied(Option<Box<UndoRecord>>),
    Undone(Box<UndoRecord>),
    /// One answer for each change asked about, in the same order.
    UndoneMany(Vec<Result<Box<UndoRecord>, Problem>>),
    History(Vec<UndoRecord>),
    Answer(Value),
    Problem(Problem),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    /// The version of Hüter the service belongs to.
    pub version: String,
    /// [`VERSION`]
    pub protocol: u32,
}

/// Names one request that waits for approval. It is random, so nobody can
/// approve a request they weren't told about.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ticket([u8; 16]);

impl Ticket {
    pub(crate) fn new() -> Result<Self, Problem> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(Problem::failed)?;
        Ok(Self(bytes))
    }
}

impl fmt::Display for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// A ticket in a log would let its reader approve the request.
impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Ticket(..)")
    }
}

impl From<Ticket> for String {
    fn from(ticket: Ticket) -> Self {
        ticket.to_string()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("not a ticket")]
pub struct NotATicket;

impl TryFrom<String> for Ticket {
    type Error = NotATicket;

    fn try_from(text: String) -> Result<Self, NotATicket> {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Ok(byte - b'0'),
            b'a'..=b'f' => Ok(byte - b'a' + 10),
            _ => Err(NotATicket),
        };
        if text.len() != 32 {
            return Err(NotATicket);
        }
        let mut bytes = [0; 16];
        for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
            *byte = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Ok(Self(bytes))
    }
}

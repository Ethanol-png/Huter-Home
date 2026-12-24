use std::time::Duration;

use hu_core::UndoRecord;
use hu_fix::{Problem, Tell};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::frame::{self, FrameError, MAX_REPLY, MAX_REQUEST};
use crate::message::{Reply, Request, Status, Ticket, VERSION};

/// The service sends something at least every 20 seconds while it works, but not
/// while it reads, or waits for Windows' prompt.
const ANSWER_TIME: Duration = Duration::from_secs(5 * 60);

/// Sends one request and returns the last reply to it. `approve` is called when
/// an administrator has to say yes; it shows Windows' prompt and returns an
/// error if the answer was no. `tell` hears how far the change is.
pub async fn ask<S>(
    mut stream: S,
    request: &Request,
    approve: impl AsyncFnOnce(Ticket) -> Result<(), Problem>,
    tell: Tell<'_>,
) -> Result<Reply, Problem>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    frame::write(&mut stream, request, MAX_REQUEST).await.map_err(broken)?;
    let mut approve = Some(approve);
    loop {
        let bytes = frame::read_bytes(&mut stream, MAX_REPLY, ANSWER_TIME).await.map_err(broken)?;
        let reply = frame::parse(&bytes).map_err(broken)?;
        match reply {
            Reply::NeedsApproval(ticket) => {
                let approve = approve.take().ok_or_else(|| Problem::failed("asked twice"))?;
                approve(ticket).await?;
            }
            Reply::Approved if !matches!(request, Request::Approve { .. }) => {}
            Reply::Progress(done) => tell(done),
            Reply::Problem(problem) => return Err(problem),
            last => return Ok(last),
        }
    }
}

fn broken(error: FrameError) -> Problem {
    match error {
        FrameError::Io(_) => Problem::NoService,
        error => Problem::failed(format!("the service gave a strange answer: {error}")),
    }
}

/// The app's side. Every call opens a connection, waits for the answer, and
/// closes it. They take a while, so don't call them on a thread that draws.
#[derive(Debug, Clone, Copy, Default)]
pub struct Client;

impl Client {
    pub fn status(self) -> Result<Status, Problem> {
        match send(&Request::Status)? {
            Reply::Status(status) => Ok(status),
            _ => Err(strange()),
        }
    }

    /// Whether a service that speaks the same language is running.
    pub fn is_ready(self) -> bool {
        self.status().is_ok_and(|status| status.protocol == VERSION)
    }

    /// Makes a change the person clicked. `None` means there was nothing to do.
    pub fn apply(
        self,
        action: &str,
        params: Value,
        finding: &str,
    ) -> Result<Option<UndoRecord>, Problem> {
        self.apply_telling(action, params, finding, &|_| ())
    }

    /// The same, for a change that takes long. `tell` hears how far it is, from 0 to
    /// 1, or `None` while nobody can tell.
    pub fn apply_telling(
        self,
        action: &str,
        params: Value,
        finding: &str,
        tell: Tell<'_>,
    ) -> Result<Option<UndoRecord>, Problem> {
        let request =
            Request::Apply { action: action.to_owned(), params, finding: finding.to_owned() };
        match send_telling(&request, tell)? {
            Reply::Applied(record) => Ok(record.map(|record| *record)),
            _ => Err(strange()),
        }
    }

    pub fn undo(self, change: &str, anyway: bool) -> Result<UndoRecord, Problem> {
        match send(&Request::Undo { change: change.to_owned(), anyway })? {
            Reply::Undone(record) => Ok(*record),
            _ => Err(strange()),
        }
    }

    /// Puts several back, asking an administrator once at most. There is one
    /// answer for each, in the same order.
    pub fn undo_many(
        self,
        changes: Vec<String>,
        anyway: bool,
    ) -> Result<Vec<Result<UndoRecord, Problem>>, Problem> {
        match send(&Request::UndoMany { changes, anyway })? {
            Reply::UndoneMany(done) => {
                Ok(done.into_iter().map(|one| one.map(|record| *record)).collect())
            }
            _ => Err(strange()),
        }
    }

    pub fn history(self) -> Result<Vec<UndoRecord>, Problem> {
        match send(&Request::History)? {
            Reply::History(history) => Ok(history),
            _ => Err(strange()),
        }
    }

    pub fn look<T: DeserializeOwned>(self, name: &str, params: Value) -> Result<T, Problem> {
        match send(&Request::Look { name: name.to_owned(), params })? {
            Reply::Answer(value) => serde_json::from_value(value).map_err(|_| strange()),
            _ => Err(strange()),
        }
    }

    /// Lets a waiting request through. Only works with administrator rights.
    pub fn approve(self, ticket: Ticket) -> Result<(), Problem> {
        match send(&Request::Approve { ticket })? {
            Reply::Approved => Ok(()),
            _ => Err(strange()),
        }
    }
}

fn strange() -> Problem {
    Problem::failed("the service gave a strange answer")
}

fn send(request: &Request) -> Result<Reply, Problem> {
    send_telling(request, &|_| ())
}

#[cfg(windows)]
fn send_telling(request: &Request, tell: Tell<'_>) -> Result<Reply, Problem> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Problem::failed)?;
    runtime.block_on(async {
        let stream = crate::windows::connect().await?;
        ask(stream, request, crate::windows::ask_administrator, tell).await
    })
}

/// The service only exists on Windows so far.
#[cfg(not(windows))]
fn send_telling(_: &Request, _: Tell<'_>) -> Result<Reply, Problem> {
    Err(Problem::NoService)
}

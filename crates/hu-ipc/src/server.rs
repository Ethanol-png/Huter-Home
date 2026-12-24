use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hu_core::UndoRecord;
use hu_fix::{Applied, Approval, Engine, Problem, Tell};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite};
use tokio::sync::{oneshot, watch};
use tokio::time::{Instant, sleep, timeout};

use crate::caller::{Caller, Verdict, Way};
use crate::frame::{self, FrameError, MAX_REPLY, MAX_REQUEST};
use crate::message::{Reply, Request, Status, Ticket, VERSION};

/// How long a request waits for someone to answer Windows' prompt. The prompt
/// itself goes away after two minutes.
const APPROVAL_TIME: Duration = Duration::from_secs(130);
/// A program that keeps asking can't fill the service up.
const MAX_WAITING: usize = 8;
/// How often progress is sent if there is some, and if there is none.
const PROGRESS_TIME: Duration = Duration::from_millis(200);
const SILENCE_TIME: Duration = Duration::from_secs(20);
const MAX_HISTORY: usize = 500;
/// The most changes one request puts back, which is more than one click makes.
pub const MAX_AT_ONCE: usize = 200;
const MAX_FINDING_ID: usize = 200;

/// The service's side: the engine, and the requests that wait for approval.
pub struct Service {
    engine: Arc<Engine>,
    version: String,
    waiting: Mutex<HashMap<Ticket, oneshot::Sender<()>>>,
}

impl Service {
    pub fn new(engine: Engine, version: impl Into<String>) -> Self {
        Self {
            engine: Arc::new(engine),
            version: version.into(),
            waiting: Mutex::new(HashMap::new()),
        }
    }

    /// Runs something slow without holding up other connections. A panic in it
    /// ends this request, not the service.
    async fn work<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Engine) -> Result<T, Problem> + Send + 'static,
    ) -> Result<T, Problem> {
        let engine = Arc::clone(&self.engine);
        tokio::task::spawn_blocking(move || job(&engine))
            .await
            .unwrap_or_else(|_| Err(Problem::failed("something inside Hüter broke")))
    }

    fn approve(&self, ticket: &Ticket) -> Result<(), Problem> {
        let waiting = self.waiting().remove(ticket);
        waiting.and_then(|waiting| waiting.send(()).ok()).ok_or(Problem::TooLate)
    }

    fn wait_for_approval(&self) -> Result<Waiting<'_>, Problem> {
        let ticket = Ticket::new()?;
        let (approve, approved) = oneshot::channel();
        let mut waiting = self.waiting();
        if waiting.len() >= MAX_WAITING {
            return Err(Problem::failed("too many changes are waiting for approval"));
        }
        waiting.insert(ticket.clone(), approve);
        Ok(Waiting { service: self, ticket, approved })
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, HashMap<Ticket, oneshot::Sender<()>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A ticket that stops working when the request ends, however it ends.
struct Waiting<'a> {
    service: &'a Service,
    ticket: Ticket,
    approved: oneshot::Receiver<()>,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.service.waiting().remove(&self.ticket);
    }
}

/// Handles one connection. `identify` is called after the request has arrived,
/// because Windows can't say earlier who sent it.
///
/// An error means that the connection broke. A request that was refused or
/// failed has got a reply that says so.
pub async fn serve<S>(
    service: &Service,
    mut stream: S,
    identify: impl FnOnce(&S) -> Result<Caller, Problem>,
) -> Result<(), FrameError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let bytes = frame::read_bytes(&mut stream, MAX_REQUEST, frame::MESSAGE_TIME).await?;
    let reply = match identify(&stream) {
        Ok(caller) if caller.is_welcome() => match frame::parse(&bytes) {
            Ok(request) => match answer(service, &mut stream, caller, request).await? {
                Ok(reply) => reply,
                Err(problem) => Reply::Problem(problem),
            },
            Err(error) => Reply::Problem(Problem::bad_request(error)),
        },
        Ok(_) => Reply::Problem(Problem::NotAllowed),
        Err(problem) => Reply::Problem(problem),
    };
    frame::write(&mut stream, &reply, MAX_REPLY).await
}

/// The outer error is a broken connection, the inner one a request that can't be
/// done.
async fn answer<S: AsyncRead + AsyncWrite + Unpin>(
    service: &Service,
    stream: &mut S,
    caller: Caller,
    request: Request,
) -> Result<Result<Reply, Problem>, FrameError> {
    Ok(match request {
        Request::Status => {
            Ok(Reply::Status(Status { version: service.version.clone(), protocol: VERSION }))
        }
        Request::History => service.work(Engine::history).await.map(|mut history| {
            history.truncate(MAX_HISTORY);
            Reply::History(history.into_iter().map(without_state).collect())
        }),
        Request::Look { name, params } => service
            .work(move |engine| engine.actions().look(&name, &params))
            .await
            .map(Reply::Answer),
        Request::Approve { ticket } if caller.may_approve() => {
            service.approve(&ticket).map(|()| Reply::Approved)
        }
        Request::Approve { .. } => Err(Problem::NotAllowed),
        Request::Apply { finding, .. }
            if finding.len() > MAX_FINDING_ID || finding.contains(char::is_control) =>
        {
            Err(Problem::bad_request("that isn't the id of a finding"))
        }
        Request::Apply { action, params, finding } => {
            // Look before asking an administrator for nothing.
            let (name, with) = (action.clone(), params.clone());
            let approval = service
                .work(move |engine| {
                    let approval = engine.actions().about(&name, &with)?.approval;
                    Ok((!engine.is_done(&name, &with)?).then_some(approval))
                })
                .await;
            match approval {
                Err(problem) => Err(problem),
                Ok(None) => Ok(Reply::Applied(None)),
                Ok(Some(approval)) => {
                    match permit(service, stream, caller, approval, Way::Apply).await? {
                        Err(problem) => Err(problem),
                        Ok(()) => telling(service, stream, move |engine, tell| {
                            engine.apply_telling(&action, &params, &finding, tell)
                        })
                        .await?
                        .map(|applied| match applied {
                            Applied::AlreadyDone => Reply::Applied(None),
                            Applied::Changed(record) => {
                                Reply::Applied(Some(Box::new(without_state(*record))))
                            }
                        }),
                    }
                }
            }
        }
        Request::UndoMany { changes, .. } if changes.len() > MAX_AT_ONCE => {
            Err(Problem::bad_request("too many changes at once"))
        }
        Request::UndoMany { changes, anyway } => {
            let ids = changes.clone();
            let found = service
                .work(move |engine| {
                    Ok(ids.iter().map(|id| engine.approval_to_undo(id)).collect::<Vec<_>>())
                })
                .await;
            match found {
                Err(problem) => Err(problem),
                Ok(found) => {
                    // One yes covers them all, so the strictest rule decides. There
                    // is nothing to ask about if none of them can be undone.
                    let strictest = found.iter().flatten().copied().max_by_key(|&a| strictness(a));
                    let permitted = match strictest {
                        Some(approval) => {
                            permit(service, stream, caller, approval, Way::Undo).await?
                        }
                        None => Ok(()),
                    };
                    match permitted {
                        Err(problem) => Err(problem),
                        Ok(()) => service
                            .work(move |engine| {
                                Ok(changes
                                    .iter()
                                    .zip(found)
                                    .map(|(id, found)| {
                                        // Only what was looked at before the question.
                                        found.and_then(|_| engine.undo(id, anyway))
                                    })
                                    .map(|done| done.map(|record| Box::new(without_state(record))))
                                    .collect())
                            })
                            .await
                            .map(Reply::UndoneMany),
                    }
                }
            }
        }
        Request::Undo { change, anyway } => {
            let id = change.clone();
            let approval = service.work(move |engine| engine.approval_to_undo(&id)).await;
            match approval {
                Err(problem) => Err(problem),
                Ok(approval) => match permit(service, stream, caller, approval, Way::Undo).await? {
                    Err(problem) => Err(problem),
                    Ok(()) => service
                        .work(move |engine| engine.undo(&change, anyway))
                        .await
                        .map(|record| Reply::Undone(Box::new(without_state(record)))),
                },
            }
        }
    })
}

const fn strictness(approval: Approval) -> u8 {
    match approval {
        Approval::Never => 0,
        Approval::ToUndo => 1,
        Approval::Always => 2,
    }
}

/// Makes a change and sends how far it is. If the app goes away, the change is
/// still brought to its end.
async fn telling<S: AsyncWrite + Unpin>(
    service: &Service,
    stream: &mut S,
    change: impl FnOnce(&Engine, Tell<'_>) -> Result<Applied, Problem> + Send + 'static,
) -> Result<Result<Applied, Problem>, FrameError> {
    let (tell, mut told) = watch::channel(None);
    let work = service.work(move |engine| {
        change(engine, &|done| {
            tell.send_replace(done);
        })
    });
    tokio::pin!(work);
    let mut sent = Instant::now();
    loop {
        tokio::select! {
            biased;
            result = &mut work => return Ok(result),
            () = sleep(PROGRESS_TIME) => {}
        }
        if told.has_changed().unwrap_or(false) || sent.elapsed() >= SILENCE_TIME {
            let done: Option<f64> = *told.borrow_and_update();
            let reply = Reply::Progress(done.map(|done| done.clamp(0.0, 1.0)));
            frame::write(stream, &reply, MAX_REPLY).await?;
            sent = Instant::now();
        }
    }
}

/// Lets a change through, waits for an administrator to let it through, or
/// refuses it.
async fn permit<S: AsyncRead + AsyncWrite + Unpin>(
    service: &Service,
    stream: &mut S,
    caller: Caller,
    approval: Approval,
    way: Way,
) -> Result<Result<(), Problem>, FrameError> {
    match caller.may_change(approval, way) {
        Verdict::Allow => return Ok(Ok(())),
        Verdict::Refuse => return Ok(Err(Problem::NotAllowed)),
        Verdict::Ask => {}
    }
    let mut waiting = match service.wait_for_approval() {
        Ok(waiting) => waiting,
        Err(problem) => return Ok(Err(problem)),
    };
    frame::write(stream, &Reply::NeedsApproval(waiting.ticket.clone()), MAX_REPLY).await?;
    let answer = async {
        tokio::select! {
            approved = &mut waiting.approved => Ok(approved.is_ok()),
            // The program on the other end has nothing more to say. If this
            // returns, it is gone or up to something.
            _ = stream.read_u8() => Err(std::io::Error::from(std::io::ErrorKind::ConnectionAborted)),
        }
    };
    match timeout(APPROVAL_TIME, answer).await {
        Ok(Ok(true)) => {
            // If this can't be delivered nobody is waiting for the change, and it
            // isn't made.
            frame::write(stream, &Reply::Approved, MAX_REPLY).await?;
            Ok(Ok(()))
        }
        Ok(Err(gone)) => Err(gone.into()),
        Ok(Ok(false)) | Err(_) => Ok(Err(Problem::NotApproved)),
    }
}

/// The old state can hold another user's private data, such as the path of a
/// file. Only the service needs it.
fn without_state(mut record: UndoRecord) -> UndoRecord {
    record.before = Value::Null;
    record.after = Value::Null;
    record
}

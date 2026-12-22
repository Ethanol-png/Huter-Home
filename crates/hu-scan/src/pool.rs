//! Starts workers, hands them files, and replaces the ones that break.

use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::protocol::{Ask, Reply, read_reply, write_ask};
use crate::report::{Detection, Why};

/// Loading thousands of rules takes seconds on a slow PC.
const TIME_TO_START: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    #[error("the scanner's worker can't be started: {0}")]
    Start(#[source] io::Error),
    #[error("the scanner's worker refused the rules: {0}")]
    Rules(String),
    #[error("the scanner's worker stopped while it loaded the rules")]
    Died,
}

/// How to start a worker.
#[derive(Clone, Debug)]
pub struct WorkerSetup {
    /// `hu-scan-worker`, by its full path.
    pub program: PathBuf,
    pub rules: Arc<Vec<u8>>,
    /// The longest one file may take.
    pub patience: Duration,
}

impl WorkerSetup {
    pub fn new(program: PathBuf, rules: Vec<u8>) -> Self {
        Self { program, rules: Arc::new(rules), patience: Duration::from_secs(60) }
    }

    /// The worker next to the running program.
    pub fn beside_this_program() -> io::Result<PathBuf> {
        let name = format!("hu-scan-worker{}", std::env::consts::EXE_SUFFIX);
        let here = std::env::current_exe()?;
        Ok(here.parent().unwrap_or(Path::new("")).join(name))
    }
}

/// One worker process. It is replaced when a file breaks it.
pub struct Worker {
    setup: WorkerSetup,
    process: Option<Process>,
}

impl Worker {
    pub fn start(setup: WorkerSetup) -> Result<Self, WorkerError> {
        let process = Some(Process::start(&setup)?);
        Ok(Self { setup, process })
    }

    /// Looks at one file's content. `Err` says why there is no answer; the
    /// next file gets a new worker if this one is gone.
    pub fn check(&mut self, content: &[u8]) -> Result<Result<Vec<Detection>, Why>, WorkerError> {
        let mut process = match self.process.take() {
            // The watchdog may have fired just as the last answer came in.
            Some(process) if !process.timed_out() => process,
            _ => Process::start(&self.setup)?,
        };
        match process.ask(Ask::Scan, content, self.setup.patience) {
            Ok(Reply::Checked { detections }) => {
                self.process = Some(process);
                Ok(Ok(detections))
            }
            Ok(Reply::Failed { reason }) if reason == TIMED_OUT => {
                self.process = Some(process);
                Ok(Err(Why::TookTooLong))
            }
            // Anything else means the worker can't be trusted any more.
            // Dropping `process` ends it.
            Ok(_) => Ok(Err(Why::BrokeTheScanner)),
            Err(_) if process.timed_out() => Ok(Err(Why::TookTooLong)),
            Err(_) => Ok(Err(Why::BrokeTheScanner)),
        }
    }
}

/// What a worker answers when a rule took too long and it stopped by itself.
pub const TIMED_OUT: &str = "timed out";

struct Process {
    input: BufWriter<ChildStdin>,
    output: BufReader<ChildStdout>,
    guard: Watchdog,
}

impl Process {
    fn start(setup: &WorkerSetup) -> Result<Self, WorkerError> {
        let mut command = Command::new(&setup.program);
        command.env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // Windows programs need it to find Windows' own libraries.
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        crate::outside::no_window(&mut command);
        let mut child = command.spawn().map_err(WorkerError::Start)?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(WorkerError::Died);
        };
        let mut process = Self {
            input: BufWriter::new(input),
            output: BufReader::new(output),
            guard: Watchdog::over(child),
        };
        match process.ask(Ask::Rules, &setup.rules, TIME_TO_START) {
            Ok(Reply::Ready { .. }) => Ok(process),
            Ok(Reply::Failed { reason }) => Err(WorkerError::Rules(reason)),
            _ => Err(WorkerError::Died),
        }
    }

    fn ask(&mut self, ask: Ask, content: &[u8], patience: Duration) -> io::Result<Reply> {
        self.guard.watch(patience);
        let reply =
            write_ask(&mut self.input, ask, content).and_then(|()| read_reply(&mut self.output));
        self.guard.relax();
        reply
    }

    fn timed_out(&self) -> bool {
        *self.guard.fired.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ends the process if an answer takes too long, which also frees whoever is
/// waiting on its pipes.
struct Watchdog {
    child: Arc<Mutex<Child>>,
    fired: Arc<Mutex<bool>>,
    timer: Sender<Option<Duration>>,
}

impl Watchdog {
    fn over(child: Child) -> Self {
        let child = Arc::new(Mutex::new(child));
        let fired = Arc::new(Mutex::new(false));
        let (timer, orders) = mpsc::channel::<Option<Duration>>();
        let (watched, tell) = (Arc::clone(&child), Arc::clone(&fired));
        std::thread::spawn(move || {
            while let Ok(order) = orders.recv() {
                let Some(patience) = order else { continue };
                if orders.recv_timeout(patience) == Err(RecvTimeoutError::Timeout) {
                    *tell.lock().unwrap_or_else(PoisonError::into_inner) = true;
                    let _ = watched.lock().unwrap_or_else(PoisonError::into_inner).kill();
                    return;
                }
            }
        });
        Self { child, fired, timer }
    }

    fn watch(&self, patience: Duration) {
        let _ = self.timer.send(Some(patience));
    }

    fn relax(&self) {
        let _ = self.timer.send(None);
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
        let _ = child.wait();
    }
}

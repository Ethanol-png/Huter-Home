//! Runs a scan: walk, read, compare, ask a worker, report.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::allow::AllowList;
use crate::bundle::Bundle;
use crate::hashes::{HashSet, Sha, to_hex};
use crate::pool::{Worker, WorkerError, WorkerSetup};
use crate::protocol::MAX_CONTENT;
use crate::report::{Detection, Engine, Found, NotChecked, Report, Why, apply_brake};
use crate::walk::{Step, Walk, is_cloud_only, why_not};

/// How many unchecked files a report lists. It counts all of them.
const LISTED: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "scan/", rename = "ScanProgress"))]
pub struct Progress {
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub checked: u64,
    #[cfg_attr(feature = "bindings", ts(type = "number"))]
    pub found: u64,
    /// The folder being looked at.
    pub place: String,
}

/// Everything a scan needs. Make one per scan.
pub struct Scanner {
    pub setup: WorkerSetup,
    pub hashes: HashSet,
    pub allowed: AllowList,
    pub rules_version: String,
    /// Folders to leave out, such as the quarantine.
    pub skip: Vec<PathBuf>,
    /// How many files to check at the same time.
    pub workers: usize,
}

struct Outcome {
    checked: AtomicU64,
    found: Mutex<Vec<Found>>,
    not_checked: Mutex<(Vec<NotChecked>, u64)>,
}

impl Outcome {
    fn skip(&self, item: NotChecked) {
        let mut list = self.not_checked.lock().unwrap_or_else(PoisonError::into_inner);
        list.1 += 1;
        if list.0.len() < LISTED {
            list.0.push(item);
        }
    }
}

impl Scanner {
    pub fn new(program: PathBuf, bundle: Bundle, allowed: AllowList) -> Self {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        Self {
            setup: WorkerSetup::new(program, bundle.rules),
            hashes: bundle.hashes,
            allowed,
            rules_version: bundle.version.to_string(),
            skip: Vec::new(),
            // Leaves half the PC to the person using it.
            workers: (threads / 2).clamp(1, 4),
        }
    }

    /// Scans everything below `roots`. Only reads. Fails if no worker can be
    /// started, rather than calling files clean that nobody looked at.
    pub fn scan(
        &self,
        roots: &[PathBuf],
        stop: &AtomicBool,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Report, WorkerError> {
        let started = OffsetDateTime::now_utc();
        let clock = Instant::now();
        let outcome = Outcome {
            checked: AtomicU64::new(0),
            found: Mutex::default(),
            not_checked: Mutex::default(),
        };
        let failure = Mutex::new(None);
        // One worker first: if this fails, there is no scan.
        let first = Worker::start(self.setup.clone())?;

        let (send, files) = sync_channel::<PathBuf>(256);
        let files = Mutex::new(files);
        std::thread::scope(|scope| {
            // Dropped at the end, which tells the threads that nothing follows.
            let send = send;
            let (files, outcome, failure) = (&files, &outcome, &failure);
            let mut first = Some(first);
            let threads: Vec<_> = (0..self.workers.max(1))
                .map(|_| {
                    let worker = first.take();
                    scope.spawn(move || {
                        let result = self.work(worker, files, outcome, stop, progress);
                        if let Err(error) = result {
                            failure
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .get_or_insert(error);
                        }
                    })
                })
                .collect();
            for steps in Walk::new(roots, &self.skip) {
                for step in steps {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match step {
                        Step::Skipped(item) => outcome.skip(item),
                        Step::File(path) => {
                            let mut next = path;
                            // Not a blocking send: if every thread has given
                            // up, nobody would ever take the file.
                            while let Err(error) = send.try_send(next) {
                                next = match error {
                                    std::sync::mpsc::TrySendError::Full(item)
                                    | std::sync::mpsc::TrySendError::Disconnected(item) => item,
                                };
                                if threads.iter().all(|t| t.is_finished()) {
                                    return;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(1));
                            }
                        }
                    }
                }
            }
        });

        if let Some(error) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Err(error);
        }
        let mut found = outcome.found.into_inner().unwrap_or_else(PoisonError::into_inner);
        found.sort_by(|a, b| b.kind().cmp(&a.kind()).then_with(|| a.path.cmp(&b.path)));
        for (id, file) in found.iter_mut().enumerate() {
            file.id = id as u32;
        }
        apply_brake(&mut found);
        let (not_checked, not_checked_total) =
            outcome.not_checked.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok(Report {
            started,
            seconds: clock.elapsed().as_secs(),
            checked: outcome.checked.into_inner(),
            found,
            not_checked,
            not_checked_total,
            stopped: stop.load(Ordering::Relaxed),
            engines: vec![Engine::Fingerprint, Engine::Rules],
            rules_version: self.rules_version.clone(),
        })
    }

    fn work(
        &self,
        worker: Option<Worker>,
        files: &Mutex<Receiver<PathBuf>>,
        outcome: &Outcome,
        stop: &AtomicBool,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<(), WorkerError> {
        let mut worker = worker;
        let mut content = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            let next = files.lock().unwrap_or_else(PoisonError::into_inner).recv();
            let Ok(path) = next else { break };
            // Later workers start with their first file, so a scan of one file
            // doesn't load the rules four times.
            if worker.is_none() {
                worker = Some(Worker::start(self.setup.clone())?);
            }
            let Some(worker) = worker.as_mut() else { break };
            progress(Progress {
                checked: outcome.checked.load(Ordering::Relaxed),
                found: outcome.found.lock().unwrap_or_else(PoisonError::into_inner).len() as u64,
                place: path.parent().map(crate::report::path_text).unwrap_or_default(),
            });
            match self.check(worker, &path, &mut content)? {
                Checked::Clean => {
                    outcome.checked.fetch_add(1, Ordering::Relaxed);
                }
                Checked::Found(file) => {
                    outcome.checked.fetch_add(1, Ordering::Relaxed);
                    outcome.found.lock().unwrap_or_else(PoisonError::into_inner).push(file);
                }
                Checked::Not(why) => outcome.skip(NotChecked { path, why }),
            }
        }
        Ok(())
    }

    fn check(
        &self,
        worker: &mut Worker,
        path: &Path,
        content: &mut Vec<u8>,
    ) -> Result<Checked, WorkerError> {
        let (sha, bytes) = match read(path, content) {
            Ok(Some(read)) => read,
            Ok(None) => return Ok(Checked::Not(Why::CloudOnly)),
            Err(error) => return Ok(Checked::Not(why_not(&error))),
        };
        if self.allowed.contains(&sha) {
            return Ok(Checked::Clean);
        }
        let mut detections: Vec<Detection> = self
            .hashes
            .find(&sha)
            .map(|(kind, name)| Detection {
                engine: Engine::Fingerprint,
                kind,
                rule: name.to_owned(),
                author: None,
            })
            .into_iter()
            .collect();
        let mut missed = None;
        if bytes > MAX_CONTENT {
            missed = Some(Why::TooLarge);
        } else if bytes > 0 {
            match worker.check(content)? {
                Ok(more) => detections.extend(more),
                Err(why) => missed = Some(why),
            }
        }
        // A known bad file is reported even if it breaks the worker.
        if !detections.is_empty() {
            return Ok(Checked::Found(Found {
                id: 0,
                path: path.to_owned(),
                bytes,
                sha256: to_hex(&sha),
                detections,
                probably_mistaken: false,
            }));
        }
        Ok(missed.map_or(Checked::Clean, Checked::Not))
    }
}

impl Report {
    /// Adds what ClamAV found to a finished scan.
    pub fn add_clamav(&mut self, answer: &crate::clamav::Answer) {
        use crate::clamav::Answer;
        let (found, whole) = match answer {
            Answer::Finished(found) => (found.as_slice(), true),
            Answer::Incomplete(found) => (found.as_slice(), false),
            Answer::Stopped => (&[][..], false),
        };
        if whole {
            // Otherwise the report doesn't say that ClamAV looked at everything.
            self.engines.push(Engine::ClamAv);
        }
        let mut content = Vec::new();
        for (path, detection) in found {
            let Ok(path) = fs::canonicalize(path) else { continue };
            if let Some(file) = self.found.iter_mut().find(|file| file.path == path) {
                file.detections.push(detection.clone());
            } else if let Ok(Some((sha, bytes))) = read(&path, &mut content) {
                self.found.push(Found {
                    id: self.found.len() as u32,
                    path,
                    bytes,
                    sha256: to_hex(&sha),
                    detections: vec![detection.clone()],
                    probably_mistaken: false,
                });
            }
        }
        apply_brake(&mut self.found);
    }
}

enum Checked {
    Clean,
    Found(Found),
    Not(Why),
}

/// Reads a file and works out its fingerprint. `content` holds all of it
/// unless it is larger than [`MAX_CONTENT`]. `None` if it is only in the cloud.
fn read(path: &Path, content: &mut Vec<u8>) -> io::Result<Option<(Sha, u64)>> {
    let metadata = fs::symlink_metadata(path)?;
    if is_cloud_only(&metadata) {
        return Ok(None);
    }
    // It may have been swapped for a link or a pipe since it was listed.
    if !metadata.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut file = File::open(path)?;
    content.clear();
    (&mut file).take(MAX_CONTENT).read_to_end(content)?;
    let mut hasher = Sha256::new();
    hasher.update(&*content);
    let mut bytes = content.len() as u64;
    let mut rest = vec![0; if bytes == MAX_CONTENT { 1 << 20 } else { 0 }];
    while !rest.is_empty() {
        match file.read(&mut rest) {
            Ok(0) => break,
            Ok(read) => {
                hasher.update(&rest[..read]);
                bytes += read as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(Some((hasher.finalize().into(), bytes)))
}

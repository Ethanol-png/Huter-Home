//! Fills a piece with the contents of many files, one after the other.
//!
//! Small files share a piece, because writing thousands of tiny files to a USB
//! stick takes hours. A large file is spread over several.

use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

use hu_vault::VaultPath;
use sha2::{Digest, Sha256};

use crate::version::{Hash, Modified, Part};

/// Size of a full piece. Fits every format a stick comes with.
pub(crate) const PIECE: u64 = 64 * 1024 * 1024;

/// A file that has to be stored.
pub(crate) struct Job {
    pub path: VaultPath,
    pub local: PathBuf,
    /// What it was when it was listed. Only used to show progress.
    pub size: u64,
    pub modified: Modified,
}

/// A file that was read to its end.
pub(crate) struct Stored {
    pub path: VaultPath,
    pub modified: Modified,
    pub size: u64,
    pub hash: Hash,
    pub parts: Vec<Part>,
}

struct Current {
    job: Job,
    file: File,
    hash: Sha256,
    size: u64,
    parts: Vec<Part>,
}

/// Reads the waiting files. Ends after each piece; [`Packer::next_piece`]
/// carries on where it stopped.
pub(crate) struct Packer<'a> {
    waiting: VecDeque<Job>,
    current: Option<Current>,
    piece: u32,
    filled: u64,
    limit: u64,
    /// Files whose last byte is in the piece being filled.
    pub stored: Vec<Stored>,
    /// Files that couldn't be read, and why.
    pub failed: Vec<(Job, String)>,
    /// Whether `progress` asked to stop.
    pub stopped: bool,
    progress: &'a mut dyn FnMut(u64) -> bool,
}

impl<'a> Packer<'a> {
    /// `progress` gets the number of bytes just read, and returns `false` to
    /// stop.
    pub fn new(jobs: Vec<Job>, limit: u64, progress: &'a mut dyn FnMut(u64) -> bool) -> Self {
        Self {
            waiting: jobs.into(),
            current: None,
            piece: 0,
            filled: 0,
            limit,
            stored: Vec::new(),
            failed: Vec::new(),
            stopped: false,
            progress,
        }
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() && self.current.is_none()
    }

    /// Starts filling the piece with this number.
    pub fn next_piece(&mut self, piece: u32) {
        self.piece = piece;
        self.filled = 0;
    }

    /// Opens the next file that can be opened.
    fn advance(&mut self) -> bool {
        while let Some(job) = self.waiting.pop_front() {
            match File::open(&job.local) {
                Ok(file) => {
                    let hash = Sha256::new();
                    self.current = Some(Current { job, file, hash, size: 0, parts: Vec::new() });
                    return true;
                }
                Err(err) => self.failed.push((job, err.to_string())),
            }
        }
        false
    }
}

impl Read for Packer<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let room = self.limit - self.filled;
            if room == 0 || (self.current.is_none() && !self.advance()) {
                return Ok(0);
            }
            let Some(current) = &mut self.current else { return Ok(0) };
            let want = buf.len().min(usize::try_from(room).unwrap_or(usize::MAX));
            match current.file.read(&mut buf[..want]) {
                Ok(0) => {
                    if let Some(Current { job, hash, size, parts, .. }) = self.current.take() {
                        self.stored.push(Stored {
                            path: job.path,
                            modified: job.modified,
                            size,
                            hash: hash.finalize().into(),
                            parts,
                        });
                    }
                }
                Ok(n) => {
                    let len = n as u64;
                    current.hash.update(&buf[..n]);
                    current.size += len;
                    match current.parts.last_mut() {
                        Some(last) if last.0 == self.piece => last.2 += len,
                        _ => current.parts.push(Part(self.piece, self.filled, len)),
                    }
                    self.filled += len;
                    if !(self.progress)(len) {
                        self.stopped = true;
                        return Err(io::Error::other("stopped"));
                    }
                    return Ok(n);
                }
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                // What was read of it stays in the piece, unused.
                Err(err) => {
                    if let Some(current) = self.current.take() {
                        self.failed.push((current.job, err.to_string()));
                    }
                }
            }
        }
    }
}

//! Long jobs: one at a time, off the main thread, with progress and Stop.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hu_cleaner::Progress;
use tauri::ipc::{Channel, IpcResponse};

#[derive(Clone, Default)]
pub struct Jobs(Arc<Shared>);

#[derive(Default)]
struct Shared {
    running: AtomicBool,
    stop: AtomicBool,
}

impl Jobs {
    /// Runs `work` on a worker thread. A second job has to wait for its turn, so
    /// that two of them can't fight over the same files.
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let shared = Arc::clone(&self.0);
        if shared.running.swap(true, Ordering::AcqRel) {
            return Err("Hüter is still busy with something else on this screen.".to_owned());
        }
        shared.stop.store(false, Ordering::Release);
        background(move || {
            // Runs even if `work` panics, or no job could ever start again.
            let _done = Done(&shared.running);
            work(&shared.stop)
        })
        .await
    }

    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::Release);
    }
}

struct Done<'a>(&'a AtomicBool);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// For short work that reads or writes files.
pub async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "Something went wrong inside Hüter. Nothing more was changed.".to_owned())?
}

/// Sends progress to the screen, at most ten times a second.
pub fn to_screen(channel: Channel<Progress>) -> impl Fn(Progress) + Sync {
    let last = Mutex::new(None::<Instant>);
    move |progress| {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_none_or(|last| last.elapsed() >= Duration::from_millis(100)) {
            *last = Some(Instant::now());
            send(&channel, progress);
        }
    }
}

pub fn send<T: IpcResponse>(channel: &Channel<T>, message: T) {
    // The screen may have closed. The job goes on.
    let _ = channel.send(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_job_at_a_time_and_a_crash_does_not_block_the_next() {
        tauri::async_runtime::block_on(async {
            let jobs = Jobs::default();
            let other = jobs.clone();
            let (started, wait) = std::sync::mpsc::channel();
            let first = tauri::async_runtime::spawn(async move {
                other
                    .run(move |stop| {
                        started.send(()).map_err(|e| e.to_string())?;
                        while !stop.load(Ordering::Acquire) {
                            std::thread::yield_now();
                        }
                        Ok(1)
                    })
                    .await
            });
            wait.recv().unwrap();
            assert!(jobs.run(|_| Ok(2)).await.unwrap_err().contains("busy"));
            jobs.stop();
            assert_eq!(first.await.unwrap(), Ok(1));

            let crashed: Result<(), String> = jobs.run(|_| panic!("on purpose")).await;
            assert!(crashed.is_err());
            assert_eq!(jobs.run(|stop| Ok(stop.load(Ordering::Acquire))).await, Ok(false));
        });
    }
}

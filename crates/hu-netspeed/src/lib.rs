//! The network speed test, over the open ndt7 protocol.
//! <https://github.com/m-lab/ndt-server/blob/main/spec/ndt7-protocol.md>

mod delay;
mod ndt7;
mod results;
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

pub use delay::{Delay, Grade};
pub use results::{Agreed, Every, Plan, ResultError, Results, Speed};
pub use server::{Server, find_server};

#[derive(Debug, thiserror::Error)]
pub enum SpeedError {
    #[error("no test server is free right now")]
    NoServer,
    #[error("the test server couldn't be reached: {0}")]
    NoConnection(String),
    #[error("the test server gave an unexpected answer: {0}")]
    BadAnswer(String),
    #[error("the test was stopped")]
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub enum Stage {
    Delay,
    Download,
    Upload,
}

/// Where the test is. Sent a few times a second.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Progress {
    pub stage: Stage,
    /// 0 to 1, of this stage.
    pub done: f64,
    /// The speed so far.
    pub mbps: Option<f64>,
}

/// One finished test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Measured {
    /// Where the test server is, such as "Hamburg, DE".
    pub place: String,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    /// Delay of the idle line.
    pub delay: Delay,
    /// Delay while downloading and while uploading, in milliseconds.
    pub busy_download_ms: Option<f64>,
    pub busy_upload_ms: Option<f64>,
    /// How well the line copes with being busy ("bufferbloat").
    pub grade: Option<Grade>,
    /// Share of the download that had to be sent again, in percent. A few get
    /// lost on purpose while the test looks for the limit.
    pub sent_again: Option<f64>,
}

/// Lets another thread stop a test.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn check(&self) -> Result<(), SpeedError> {
        if self.0.load(Ordering::Relaxed) { Err(SpeedError::Stopped) } else { Ok(()) }
    }
}

/// Runs the whole test, about 22 seconds.
pub fn run(
    server: &Server,
    stop: &Stop,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Measured, SpeedError> {
    run_with(server, &server::tls()?, stop, progress)
}

fn run_with(
    server: &Server,
    tls: &Arc<rustls::ClientConfig>,
    stop: &Stop,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Measured, SpeedError> {
    let address = server.address()?;
    let delay = delay::idle(address, stop, &|done| {
        progress(Progress { stage: Stage::Delay, done, mbps: None });
    })?;
    let report = |stage| move |done, mbps| progress(Progress { stage, done, mbps: Some(mbps) });
    let (download, busy_download_ms) = delay::during(address, || {
        ndt7::download(server, address, tls, stop, &report(Stage::Download))
    });
    let download = download?;
    let (upload, busy_upload_ms) =
        delay::during(address, || ndt7::upload(server, address, tls, stop, &report(Stage::Upload)));
    let worst = [busy_download_ms, busy_upload_ms].into_iter().flatten().reduce(f64::max);
    Ok(Measured {
        place: server.place.clone(),
        download_mbps: download.mbps,
        upload_mbps: upload?,
        delay,
        busy_download_ms,
        busy_upload_ms,
        grade: worst.map(|busy| Grade::of(busy - delay.ms)),
        sent_again: download.sent_again,
    })
}

#[cfg(test)]
mod tests;

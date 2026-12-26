//! The window of the small downloader. It looks for the newest release when it
//! opens, and downloads nothing more until the person says so.

#[path = "../../drive-unlock/src/look.rs"]
mod look;

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
    time::Duration,
};

use eframe::egui::{self, Ui};
use hu_release::{How, Release, Source, Trouble};

/// What can be asked of the place the releases come from. Swapped out in tests.
pub trait Releases: Send + 'static {
    /// The newest version and its size in bytes.
    fn find(&mut self) -> Result<(String, u64), String>;
    /// Downloads what was found, checks it and starts it.
    fn install(&mut self, stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), String>;
}

/// This repository's releases on GitHub.
#[derive(Default)]
pub struct GitHub {
    found: Option<(Source, Release)>,
}

impl Releases for GitHub {
    fn find(&mut self) -> Result<(String, u64), String> {
        let source = Source::github().map_err(say)?;
        // Nothing is installed as far as this program knows: any release will do.
        let none = "0.0.0".parse().map_err(|_| "That stopped unexpectedly.".to_owned())?;
        let release = source.latest(&none, time::OffsetDateTime::now_utc()).map_err(say)?;
        let release = release.ok_or_else(|| say(Trouble::NotPublished))?;
        let found = (release.version().to_string(), release.size());
        self.found = Some((source, release));
        Ok(found)
    }

    fn install(&mut self, stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        let (source, release) = self.found.as_ref().ok_or_else(|| say(Trouble::NotPublished))?;
        let folder = downloads();
        hu_release::clear(&folder);
        let ready = source.download(release, &folder, stop, |done, _| progress(done));
        ready.and_then(|ready| ready.start(How::Fresh)).map_err(say)
    }
}

/// The folder the app itself uses for its updates, which it tidies up later.
fn downloads() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    local.join("io.github.ethanol-png.huter-home").join("updates")
}

fn say(trouble: Trouble) -> String {
    let text = trouble.to_string();
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", chars.as_str())
}

enum State {
    Looking,
    Found {
        version: String,
        size: u64,
    },
    Downloading {
        size: u64,
    },
    Started,
    /// And what to try again.
    Failed {
        text: String,
        found: Option<(String, u64)>,
    },
}

enum Done<R> {
    Found(R, Result<(String, u64), String>),
    Installed(R, Result<(), String>),
}

/// The whole program.
pub struct DownloadApp<R: Releases> {
    state: State,
    /// Away while a thread is using it.
    releases: Option<R>,
    working: Option<Receiver<Done<R>>>,
    found: Option<(String, u64)>,
    stop: Arc<AtomicBool>,
    done: Arc<AtomicU64>,
}

impl<R: Releases> DownloadApp<R> {
    pub fn new(ctx: &egui::Context, releases: R) -> Self {
        look::apply(ctx);
        let mut app = Self {
            state: State::Looking,
            releases: Some(releases),
            working: None,
            found: None,
            stop: Arc::default(),
            done: Arc::default(),
        };
        app.look(ctx);
        app
    }

    /// Whether something is still being worked on.
    pub fn is_busy(&self) -> bool {
        self.working.is_some()
    }

    fn start(&mut self, ctx: &egui::Context, job: impl FnOnce(R) -> Done<R> + Send + 'static) {
        let Some(releases) = self.releases.take() else { return };
        let (send, receive) = channel();
        let ctx = ctx.clone();
        self.working = Some(receive);
        thread::spawn(move || {
            let _ = send.send(job(releases));
            ctx.request_repaint();
        });
    }

    fn look(&mut self, ctx: &egui::Context) {
        self.state = State::Looking;
        self.start(ctx, |mut releases| {
            let found = releases.find();
            Done::Found(releases, found)
        });
    }

    fn install(&mut self, ctx: &egui::Context, size: u64) {
        self.state = State::Downloading { size };
        self.stop.store(false, Ordering::Release);
        self.done.store(0, Ordering::Release);
        let (stop, done) = (Arc::clone(&self.stop), Arc::clone(&self.done));
        let repaint = ctx.clone();
        self.start(ctx, move |mut releases| {
            let result = releases.install(&stop, &mut |bytes| {
                done.store(bytes, Ordering::Release);
                repaint.request_repaint_after(Duration::from_millis(100));
            });
            Done::Installed(releases, result)
        });
    }

    fn catch_up(&mut self) {
        let Some(receive) = &self.working else { return };
        let done = match receive.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.working = None;
                self.state = State::Failed {
                    text: "That stopped unexpectedly. Close this and start it again.".into(),
                    found: None,
                };
                return;
            }
        };
        self.working = None;
        match done {
            Done::Found(releases, result) => {
                self.releases = Some(releases);
                self.state = match result {
                    Ok((version, size)) => {
                        self.found = Some((version.clone(), size));
                        State::Found { version, size }
                    }
                    Err(text) => State::Failed { text, found: None },
                };
            }
            Done::Installed(releases, result) => {
                self.releases = Some(releases);
                self.state = match result {
                    Ok(()) => State::Started,
                    Err(text) => State::Failed { text, found: self.found.clone() },
                };
            }
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        let mut install = None;
        let mut again = false;
        look::card(ui, |ui| {
            ui.heading("Get Hüter Home");
            match &self.state {
                State::Looking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Looking for the newest version…");
                    });
                }
                State::Found { version, size } => {
                    ui.label(format!(
                        "Version {version} is ready. The download is {} and comes from \
                         Hüter's page on GitHub.",
                        megabytes(*size)
                    ));
                    ui.colored_label(
                        look::TEXT_2,
                        "Its signature is checked before anything is started. Windows then asks \
                         for permission to install.",
                    );
                    if ui.add(look::main_button("Download and install")).clicked() {
                        install = Some(*size);
                    }
                }
                State::Downloading { size } => {
                    let done = self.done.load(Ordering::Acquire);
                    let part = done as f32 / (*size).max(1) as f32;
                    ui.label(if done < *size {
                        format!("Downloading: {} of {}", megabytes(done), megabytes(*size))
                    } else {
                        "Checking the download…".to_owned()
                    });
                    ui.add(egui::ProgressBar::new(part).show_percentage());
                    if ui.button("Stop").clicked() {
                        self.stop.store(true, Ordering::Release);
                    }
                }
                State::Started => {
                    ui.label("The installer is open. You can close this window.");
                }
                State::Failed { text, .. } => {
                    ui.colored_label(look::DANGER_TEXT, text);
                    again = ui.add(look::main_button("Try again")).clicked();
                }
            }
        });
        if let Some(size) = install {
            self.install(ui.ctx(), size);
        }
        if again {
            match &self.state {
                State::Failed { found: Some((version, size)), .. } => {
                    self.state = State::Found { version: version.clone(), size: *size };
                }
                _ => self.look(ui.ctx()),
            }
        }
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000))
}

impl<R: Releases> eframe::App for DownloadApp<R> {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.catch_up();
        egui::CentralPanel::default().show(ui, |ui| self.show(ui));
    }
}

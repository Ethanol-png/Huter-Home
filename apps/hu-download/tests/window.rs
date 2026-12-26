//! Uses the window the way a person does, with made-up releases.
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};

use egui_kittest::{Harness, kittest::Queryable as _};
use hu_download::{DownloadApp, Releases};

/// Answers as told, and counts the downloads that were started.
struct Fake {
    find: Result<(String, u64), String>,
    install: Result<(), String>,
    asked: std::sync::Arc<AtomicBool>,
}

impl Releases for Fake {
    fn find(&mut self) -> Result<(String, u64), String> {
        self.find.clone()
    }

    fn install(&mut self, _: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        self.asked.store(true, Ordering::Release);
        progress(1);
        self.install.clone()
    }
}

type Window = Harness<'static, DownloadApp<Fake>>;

fn window(fake: Fake) -> Window {
    let mut window = Harness::builder()
        .with_size([560.0, 420.0])
        .build_eframe(|setup| DownloadApp::new(&setup.egui_ctx, fake));
    settle(&mut window);
    window
}

fn settle(window: &mut Window) {
    window.run_steps(3);
    while window.state().is_busy() {
        sleep(Duration::from_millis(10));
        window.run_steps(1);
    }
    window.run_steps(3);
}

fn found() -> Result<(String, u64), String> {
    Ok(("1.2.0".into(), 45_000_000))
}

#[test]
fn nothing_is_downloaded_until_the_button_is_pressed() {
    let asked = std::sync::Arc::<AtomicBool>::default();
    let mut window = window(Fake { find: found(), install: Ok(()), asked: asked.clone() });
    window.get_by_label_contains("Version 1.2.0 is ready. The download is 45 MB");
    picture(&mut window, "found");
    assert!(!asked.load(Ordering::Acquire));
    window.get_by_label("Download and install").click();
    settle(&mut window);
    assert!(asked.load(Ordering::Acquire));
    window.get_by_label_contains("The installer is open");
}

#[test]
fn a_refused_download_says_why_and_can_be_tried_again() {
    let fake = Fake {
        find: found(),
        install: Err("The release was refused.".into()),
        asked: Default::default(),
    };
    let mut window = window(fake);
    window.get_by_label("Download and install").click();
    settle(&mut window);
    window.get_by_label("The release was refused.");
    window.get_by_label("Try again").click();
    settle(&mut window);
    window.get_by_label("Download and install");
}

#[test]
fn with_nothing_to_download_there_is_no_button_for_it() {
    let fake = Fake {
        find: Err("No release of Hüter has been published yet.".into()),
        install: Ok(()),
        asked: Default::default(),
    };
    let mut window = window(fake);
    window.get_by_label("No release of Hüter has been published yet.");
    assert!(window.query_by_label("Download and install").is_none());
    picture(&mut window, "nothing");
}

#[cfg(feature = "pictures")]
fn picture(window: &mut Window, name: &str) {
    let folder = std::env::var("HU_PICTURES").unwrap();
    window.render().unwrap().save(format!("{folder}/download-{name}.png")).unwrap();
}

#[cfg(not(feature = "pictures"))]
fn picture(_: &mut Window, _: &str) {}

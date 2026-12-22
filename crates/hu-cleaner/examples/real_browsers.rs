//! Signs in to a small local website with the real browsers on this PC,
//! cleans, and looks whether the sign-in is still there.
//!
//! It uses the browsers' real profiles, so it is meant for a throwaway machine
//! such as a CI runner: `cargo run -p hu-cleaner --example real_browsers -- --yes`

use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use hu_cleaner::holding::IfTaken;
use hu_cleaner::{Control, Guard, HoldingArea, Locations, junk, rules};

type Failure = Box<dyn std::error::Error>;

const BROWSERS: &[(&str, &str, Option<&str>)] = &[
    ("chrome", r"Google\Chrome\Application\chrome.exe", Some(r"Google\Chrome\User Data")),
    ("edge", r"Microsoft\Edge\Application\msedge.exe", Some(r"Microsoft\Edge\User Data")),
    ("firefox", r"Mozilla Firefox\firefox.exe", None),
];

/// What the browser sent when it last opened each address.
type Seen = Arc<Mutex<HashMap<String, bool>>>;

fn main() -> Result<(), Failure> {
    if std::env::args().nth(1).as_deref() != Some("--yes") {
        return Err("this uses your real browser profiles; add --yes on a throwaway PC".into());
    }
    let locations = Locations::of_this_pc();
    let local = locations.local_app_data.clone().ok_or("this only works on Windows")?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let seen = Seen::default();
    std::thread::spawn({
        let seen = Arc::clone(&seen);
        move || listener.incoming().flatten().for_each(|visit| drop(answer(visit, &seen)))
    });

    let area = tempfile::tempdir_in(&local)?;
    let holding = HoldingArea::open(area.path())?;
    let mut tested = 0;
    for (name, exe, user_data) in BROWSERS {
        let Some(exe) = locations.program_files.iter().map(|p| p.join(exe)).find(|p| p.exists())
        else {
            println!("{name}: not installed");
            continue;
        };
        let user_data = user_data.map(|below| local.join(below));
        let visit = |page: &str| -> Result<bool, Failure> {
            open(&exe, user_data.as_deref(), &format!("http://127.0.0.1:{port}/{name}/{page}"))?;
            let seen = seen.lock().map_err(|_| "the website stopped")?;
            Ok(*seen.get(&format!("/{name}/{page}")).ok_or(format!("{name} didn't open {page}"))?)
        };
        visit("sign-in")?;
        expect(visit("before")?, &format!("{name} keeps a sign-in by itself"))?;

        let cleaned = clean(&locations, &holding, name, None)?;
        println!("{name}: a default clean moved {} files", cleaned.moved.files);
        expect(visit("after-default")?, &format!("{name} is signed in after a default clean"))?;

        let cleaned = clean(&locations, &holding, name, Some("browser-cookies"))?;
        expect(!visit("after-cookies")?, &format!("{name} is signed out once cookies go"))?;
        // The visit made a new, empty cookie file where the old one belongs.
        let batch = cleaned.moved.batch.ok_or("the cookies weren't moved")?;
        clean(&locations, &holding, name, Some("browser-cookies"))?;
        let restored = holding.restore(batch, None, IfTaken::Skip)?;
        println!("{name}: restored {} files", restored.files);
        expect(visit("restored")?, &format!("{name} is signed in again after a restore"))?;
        tested += 1;
    }
    expect(tested > 0, "at least one browser was tested")
}

fn expect(holds: bool, what: &str) -> Result<(), Failure> {
    println!("{}: {what}", if holds { "ok" } else { "FAILED" });
    if holds { Ok(()) } else { Err(what.into()) }
}

/// Cleans what is ticked by default, or one kind of data in one browser.
fn clean(
    locations: &Locations,
    holding: &HoldingArea,
    browser: &str,
    kind: Option<&str>,
) -> Result<junk::Cleaned, Failure> {
    let guard = Guard::new(locations, &[holding.folder()]);
    let control = Control::unattended();
    let now = SystemTime::now();
    let preview = junk::preview(rules::all(locations), &guard, &control, now);
    let mut chosen = BTreeSet::new();
    for group in preview.groups() {
        let same = group.browser.as_ref().is_some_and(|profile| profile.browser.id() == browser);
        if same {
            println!("  {}: {} items, blocked: {:?}", group.key, group.items, group.blocked);
        }
        if same && kind == Some(group.rule) {
            chosen.extend(preview.whole_group(&group.key));
        }
    }
    if kind.is_none() {
        chosen = preview.recommended();
    }
    let cleaned = junk::apply(&preview, &chosen, &guard, holding, &control, now)?;
    for skipped in &cleaned.moved.skipped {
        println!("  left alone: {} ({})", skipped.path.display(), skipped.reason);
    }
    Ok(cleaned)
}

/// Opens one page without a window and waits until the browser has closed.
fn open(exe: &Path, user_data: Option<&Path>, address: &str) -> Result<(), Failure> {
    let picture: PathBuf = std::env::temp_dir().join("hueter-real-browsers.png");
    let mut command = Command::new(exe);
    match user_data {
        Some(folder) => {
            command.args(["--headless=new", "--no-first-run", "--disable-gpu", "--dump-dom"]);
            command.arg(format!("--user-data-dir={}", folder.display()));
        }
        None => {
            command.args(["--headless", "--screenshot"]).arg(&picture);
        }
    }
    let mut browser = command.arg(address).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let end = Instant::now() + Duration::from_secs(60);
    while browser.try_wait()?.is_none() {
        if Instant::now() > end {
            browser.kill()?;
            return Err(format!("{} didn't close", exe.display()).into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Helper processes of the browser may take a moment longer.
    std::thread::sleep(Duration::from_secs(3));
    Ok(())
}

fn answer(mut visit: TcpStream, seen: &Seen) -> Result<(), Failure> {
    visit.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut request = Vec::new();
    let mut part = [0; 4096];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
        match visit.read(&mut part)? {
            0 => return Ok(()),
            length => request.extend(&part[..length]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let address = request.split(' ').nth(1).unwrap_or_default().to_owned();
    let (_, name_and_page) = address.split_at(1.min(address.len()));
    let name = name_and_page.split('/').next().unwrap_or_default();
    let signed_in = request.contains(&format!("{name}-session=yes"));
    let cookie = if address.ends_with("/sign-in") {
        format!("Set-Cookie: {name}-session=yes; Max-Age=864000; Path=/\r\n")
    } else {
        String::new()
    };
    if !address.ends_with("favicon.ico") {
        seen.lock().map_err(|_| "poisoned")?.insert(address, signed_in);
    }
    let page = "<!doctype html><title>Test</title><p>Hello";
    write!(
        visit,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{cookie}Content-Length: {}\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    )?;
    Ok(())
}

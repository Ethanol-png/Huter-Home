//! Commands for the "Network" screen. Looking around is done in `hu-netscan`,
//! the speed test in `hu-netspeed`, and changes go to the service, which has
//! the same actions as `hu-firewall` and `hu-dns`.

use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use hu_core::{Catalog, TextRef, UndoRecord};
use hu_dns::Provider;
use hu_firewall::{
    Block, Kind, LockDown, Network, OwnRule, Profiles, RemoveRule, SetKind, Target, TravelMode,
};
use hu_fix::{Action, Problem};
use hu_ipc::Client;
use hu_netscan::connections::App;
use hu_netscan::devices::{Device, Known};
use hu_netscan::doors::{DeviceDoor, PcDoor, Share};
use hu_netscan::flaws;
use hu_netscan::outages::{Log, Outage};
use hu_netscan::wifi::{Advice, Nearby};
use hu_netscan::{
    Country, Home, LookError, Mac, connections, country, dns, doors, internet, outages, wifi,
};
use hu_netspeed::{Every, Plan, Progress, Results, Speed, SpeedError, Stop};
use hu_watch::Level;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, ipc::Channel};
use time::OffsetDateTime;

use crate::folders;

mod apps;

use apps::KnownApps;

/// Marks the changes that travel mode made, so that ending it takes back all of
/// them and nothing else.
const TRAVEL: &str = "network.travel";

/// A sentence for the person.
type Answer<T> = Result<T, String>;

/// The speed test that is running, and turns for the files.
#[derive(Default)]
pub struct Running(Mutex<Option<Stop>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs slow work away from the window.
async fn work<T: Send + 'static>(job: impl FnOnce() -> Answer<T> + Send + 'static) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "That stopped unexpectedly. Try it again.".to_owned())?
}

fn look_failed(error: LookError) -> String {
    match error {
        LookError::NotConnected => "This PC isn't connected to a network.",
        // Windows' own functions don't answer this way, and if one ever did,
        // the platform would not be the reason.
        LookError::Unsupported if cfg!(windows) => "Windows doesn't offer this on this PC.",
        LookError::Unsupported => folders::ONLY_ON_WINDOWS,
        LookError::NoWifi => {
            "This PC has no Wi-Fi that Windows can use, so there are no networks to show."
        }
        LookError::WifiServiceStopped => {
            "Windows' Wi-Fi service (WLAN AutoConfig) isn't running, so Hüter can't look for networks. On a PC without Wi-Fi that is expected. If this PC has Wi-Fi, restart it and look again."
        }
        LookError::WifiOff => "Wi-Fi is switched off on this PC. Switch it on and look again.",
        LookError::NeedsPermission => {
            "Windows only shows nearby Wi-Fi to apps that may use your location. You can allow it in Windows' settings, under Privacy & security, Location."
        }
        LookError::NoConnection => {
            "Hüter couldn't reach a server on the internet. Check the internet connection and try again."
        }
        LookError::BadAnswer => {
            "A server on the internet gave an unexpected answer. Try again later."
        }
        // The details are Windows' or a library's own words.
        LookError::Failed(_) => "Hüter couldn't read that from Windows. Try it again.",
    }
    .to_owned()
}

fn flaws_failed(error: LookError) -> String {
    match error {
        LookError::NoConnection => {
            "Hüter couldn't reach the list of known flaws. Check the internet connection and try again."
        }
        LookError::BadAnswer => {
            "The list of known flaws gave an unexpected answer. Try again later."
        }
        other => return look_failed(other),
    }
    .to_owned()
}

fn internet_failed(error: LookError) -> String {
    match error {
        LookError::NoConnection => {
            "Hüter couldn't reach the services that say what the internet sees of your home. Check the internet connection and try again."
        }
        LookError::BadAnswer => {
            "A service that says what the internet sees of your home gave an unexpected answer. Try again later."
        }
        other => return look_failed(other),
    }
    .to_owned()
}

fn speed_failed(error: SpeedError) -> String {
    match error {
        SpeedError::NoServer => "No test server is free right now. Try again in a few minutes.",
        SpeedError::NoConnection(_) => {
            "Hüter couldn't reach a speed test server. Check the internet connection and try again."
        }
        SpeedError::BadAnswer(_) => {
            "The speed test server gave an unexpected answer. Try again later."
        }
        SpeedError::Stopped => "The test was stopped.",
    }
    .to_owned()
}

fn not_saved(error: impl std::fmt::Display) -> String {
    format!("Hüter can't use its own file for this: {error}.")
}

fn not_changed(problem: &Problem) -> String {
    match Catalog::load("en") {
        Ok(catalog) => {
            let words = catalog.words(&problem.text());
            format!("{}. {}", words.title, words.means)
        }
        Err(_) => problem.to_string(),
    }
}

fn own_file(name: &str) -> Answer<PathBuf> {
    folders::network(name).ok_or_else(|| folders::NO_FOLDER.to_owned())
}

/// Changes a file. One at a time, so that nothing gets lost.
fn in_turn<T>(change: impl FnOnce() -> Answer<T>) -> Answer<T> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = lock(&TURN);
    change()
}

/// The lists this screen keeps about the home and this PC.
pub(super) fn is_own_file(name: &str) -> bool {
    name.ends_with(".json")
}

/// Deletes them, while nothing else is changing one.
pub(super) fn forget(folder: &std::path::Path) -> Answer<()> {
    in_turn(|| {
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(not_saved(error)),
        };
        let mut paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(not_saved)?;
            if entry.file_name().to_str().is_some_and(is_own_file) {
                paths.push(entry.path());
            }
        }
        super::own_data::remove(&paths)
    })
}

fn with_devices<T>(change: impl FnOnce(&mut Known) -> T) -> Answer<T> {
    let path = own_file("devices.json")?;
    in_turn(|| {
        let mut known = Known::load(&path).map_err(not_saved)?;
        let before = known.clone();
        let result = change(&mut known);
        if known != before {
            known.save(&path).map_err(not_saved)?;
        }
        Ok(result)
    })
}

fn with_results<T>(change: impl FnOnce(&mut Results) -> Answer<T>) -> Answer<T> {
    let path = own_file("speeds.json")?;
    in_turn(|| {
        let mut results = Results::load(&path).map_err(not_saved)?;
        let before = results.clone();
        let result = change(&mut results)?;
        if results != before {
            results.save(&path).map_err(not_saved)?;
        }
        Ok(result)
    })
}

fn with_apps<T>(change: impl FnOnce(&mut KnownApps) -> T) -> Answer<T> {
    let path = own_file("apps.json")?;
    in_turn(|| {
        let mut apps = KnownApps::load(&path).map_err(not_saved)?;
        let before = apps.clone();
        let result = change(&mut apps);
        if apps != before {
            apps.save(&path).map_err(not_saved)?;
        }
        Ok(result)
    })
}

// Devices

/// The network and the devices on it.
#[derive(Serialize)]
pub struct Devices {
    wifi: bool,
    link_speed: Option<u64>,
    /// The router's address in the device list, if it answered.
    router: Option<Mac>,
    devices: Vec<Device>,
}

/// Looks around and remembers what is there. Returns what is new too.
fn look_around() -> Answer<(Home, Vec<Device>, Vec<Device>)> {
    let home = Home::look().map_err(look_failed)?;
    let seen = hu_netscan::devices::look(&home).map_err(look_failed)?;
    let (new, all) = with_devices(|known| {
        let new = known.update(&home, &seen, OffsetDateTime::now_utc());
        (new, known.devices(&home))
    })?;
    Ok((home, all, new))
}

/// The devices from the last look, or from a new one, which takes four seconds.
#[tauri::command]
pub async fn network_devices(look: bool) -> Answer<Devices> {
    work(move || {
        let (home, devices) = if look {
            let (home, devices, _) = look_around()?;
            (home, devices)
        } else {
            let home = Home::look().map_err(look_failed)?;
            let devices = with_devices(|known| known.devices(&home))?;
            (home, devices)
        };
        Ok(Devices {
            wifi: home.wifi,
            link_speed: home.link_speed,
            router: home.router_mac,
            devices,
        })
    })
    .await
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum DeviceChange {
    /// The person knows it.
    Accept,
    /// An empty name goes back to what the device calls itself.
    Rename {
        name: String,
    },
    Forget,
}

/// Changes Hüter's own list. The device doesn't notice.
#[tauri::command]
pub async fn network_change_device(mac: Mac, change: DeviceChange) -> Answer<()> {
    work(move || {
        let home = Home::look().map_err(look_failed)?;
        let found = with_devices(|known| match &change {
            DeviceChange::Accept => known.accept(&home, mac),
            DeviceChange::Rename { name } => known.rename(&home, mac, name),
            DeviceChange::Forget => known.forget(&home, mac),
        })?;
        if found { Ok(()) } else { Err("That device isn't on the list any more.".to_owned()) }
    })
    .await
}

// Open doors

/// A program that waits for others to connect.
#[derive(Serialize)]
pub struct Door {
    #[serde(flatten)]
    door: PcDoor,
    /// Whether the firewall lets others through to it on this network. Nothing
    /// if Windows can't say.
    reachable: Option<bool>,
}

#[derive(Serialize)]
pub struct Doors {
    doors: Vec<Door>,
    /// Nothing if they couldn't be read.
    shares: Option<Vec<Share>>,
}

/// What on this PC lets others connect.
#[tauri::command]
pub async fn network_doors() -> Answer<Doors> {
    work(|| {
        let pc = hu_firewall::this_pc();
        let doors = doors::on_this_pc().map_err(look_failed)?;
        let reachable = |door: &PcDoor| {
            let path = door.path.as_ref()?;
            pc.lets_in(path.as_ref(), door.port).ok()?
        };
        Ok(Doors {
            doors: doors
                .into_iter()
                .map(|door| Door { reachable: reachable(&door), door })
                .collect(),
            shares: doors::shares().ok(),
        })
    })
    .await
}

/// Knocks on the well-known doors of the devices at home. Only when the person
/// asks: some devices write it down.
#[tauri::command]
pub async fn network_device_doors() -> Answer<Vec<DeviceDoor>> {
    work(|| {
        let home = Home::look().map_err(look_failed)?;
        let devices = with_devices(|known| known.devices(&home))?;
        Ok(doors::on_devices(&devices))
    })
    .await
}

// Apps and connections

#[derive(Serialize)]
pub struct Apps {
    apps: Vec<App>,
    /// Files of the apps that used the network for the first time, and that the
    /// person hasn't seen yet.
    new: Vec<String>,
}

#[tauri::command]
pub async fn network_apps() -> Answer<Apps> {
    work(|| {
        let apps = connections::look().map_err(look_failed)?;
        let new = with_apps(|known| {
            known.note(&apps);
            known.new_ones()
        })?;
        Ok(Apps { apps, new })
    })
    .await
}

/// The person has seen this app and keeps it as it is.
#[tauri::command]
pub async fn network_accept_app(path: String) -> Answer<()> {
    work(move || with_apps(|known| known.accept(&path))).await
}

/// The name that belongs to an address. Asks this PC's own DNS server.
#[tauri::command]
pub async fn network_name_of(address: IpAddr) -> Answer<Option<String>> {
    work(move || {
        let home = Home::look().map_err(look_failed)?;
        let server = *home.dns.first().ok_or("This PC has no DNS server.")?;
        // An address without a name is the usual case, and not a mistake.
        Ok(dns::name_of(server, address, Duration::from_secs(2)).unwrap_or_default())
    })
    .await
}

// DNS, the internet's view, Wi-Fi and outages

#[tauri::command]
pub async fn network_dns() -> Answer<dns::Report> {
    work(|| Ok(dns::look(&Home::look().map_err(look_failed)?))).await
}

/// Only after the person said yes on the screen: it tells two companies this
/// home's address.
#[tauri::command]
pub async fn network_internet(agreed: bool) -> Answer<internet::View> {
    if !agreed {
        return Err("This needs your yes first.".to_owned());
    }
    work(|| internet::look().map_err(internet_failed)).await
}

#[derive(Serialize)]
pub struct Wifi {
    nearby: Nearby,
    advice: Advice,
}

#[tauri::command]
pub async fn network_wifi() -> Answer<Wifi> {
    work(|| {
        let nearby = wifi::look().map_err(look_failed)?;
        Ok(Wifi { advice: nearby.advice(), nearby })
    })
    .await
}

#[tauri::command]
pub async fn network_outages() -> Answer<Vec<Outage>> {
    work(|| Ok(Log::load(&own_file("outages.json")?).map_err(not_saved)?.outages())).await
}

// Speed test

#[derive(Serialize)]
pub struct Speeds {
    agreed: bool,
    plan: Option<Plan>,
    every: Option<Every>,
    /// Oldest first.
    speeds: Vec<Speed>,
    enough_for_today: bool,
}

impl Speeds {
    fn of(results: &Results) -> Self {
        Self {
            agreed: results.agreed().is_some(),
            plan: results.plan(),
            every: results.every(),
            speeds: results.speeds().to_vec(),
            enough_for_today: results.enough_for_today(OffsetDateTime::now_utc()),
        }
    }
}

#[tauri::command]
pub async fn network_speeds() -> Answer<Speeds> {
    work(|| with_results(|results| Ok(Speeds::of(results)))).await
}

/// Runs a speed test. `agree` is true when the person has just read that M-Lab
/// publishes the results with their address, and said yes.
#[tauri::command]
pub async fn network_test_speed(
    agree: bool,
    progress: Channel<Progress>,
    running: State<'_, Running>,
) -> Answer<Speeds> {
    let stop = Stop::default();
    {
        let mut running = lock(&running.0);
        if running.is_some() {
            return Err("A speed test is already running.".to_owned());
        }
        *running = Some(stop.clone());
    }
    let result = work(move || {
        let agreed = with_results(|results| {
            let now = OffsetDateTime::now_utc();
            if results.enough_for_today(now) {
                return Err("That is enough for today. M-Lab shares its servers with everybody, and allows 40 tests a day.".to_owned());
            }
            if agree {
                results.agree(now);
            }
            results.agreed().ok_or_else(|| "This needs your yes first.".to_owned())
        })?;
        run_speed_test(&agreed, &stop, &|now| {
            // Fails when the window is gone. The result is saved anyway.
            let _ = progress.send(now);
        })
    })
    .await;
    *lock(&running.0) = None;
    result
}

fn run_speed_test(
    agreed: &hu_netspeed::Agreed,
    stop: &Stop,
    report: &(dyn Fn(Progress) + Sync),
) -> Answer<Speeds> {
    let server = hu_netspeed::find_server(agreed).map_err(speed_failed)?;
    let measured = hu_netspeed::run(&server, stop, report).map_err(speed_failed)?;
    with_results(|results| {
        results.add(measured, OffsetDateTime::now_utc());
        Ok(Speeds::of(results))
    })
}

/// Tests the speed if the person asked for it to happen by itself and the time
/// has come. Returns whether it tried.
fn scheduled_speed_test(running: &Running) -> bool {
    let due = with_results(|results| Ok(results.due(OffsetDateTime::now_utc())));
    let Ok(Some(agreed)) = due else { return false };
    let stop = Stop::default();
    {
        let mut running = lock(&running.0);
        if running.is_some() {
            return false;
        }
        *running = Some(stop.clone());
    }
    // A test that fails is tried again later; the screen's own button says why.
    let _ = run_speed_test(&agreed, &stop, &|_| {});
    *lock(&running.0) = None;
    true
}

#[tauri::command]
pub fn network_stop_speed(running: State<'_, Running>) {
    if let Some(stop) = &*lock(&running.0) {
        stop.stop();
    }
}

/// What the person pays for, to compare with.
#[tauri::command]
pub async fn network_set_plan(plan: Option<Plan>) -> Answer<Speeds> {
    work(move || {
        with_results(|results| {
            results.set_plan(plan).map_err(|_| "That isn't a speed.".to_owned())?;
            Ok(Speeds::of(results))
        })
    })
    .await
}

/// Switches the tests that run by themselves on or off.
#[tauri::command]
pub async fn network_set_schedule(every: Option<Every>) -> Answer<Speeds> {
    work(move || {
        with_results(|results| {
            results.set_every(every);
            Ok(Speeds::of(results))
        })
    })
    .await
}

/// Compares the devices with CISA's list of flaws that attackers have used. The
/// list is downloaded at most once a day, and nothing about the devices is sent.
#[tauri::command]
pub async fn network_flaws() -> Answer<flaws::Notes> {
    work(|| {
        let path = own_file("known-flaws.json")?;
        let fresh = std::fs::metadata(&path)
            .and_then(|file| file.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < Duration::from_secs(86_400)));
        let saved = fresh
            .then(|| std::fs::read(&path).ok())
            .flatten()
            .and_then(|bytes| flaws::Catalog::read(&bytes).ok());
        let catalog = match saved {
            Some(catalog) => catalog,
            None => {
                let catalog = flaws::download().map_err(flaws_failed)?;
                // Without the copy the next check downloads it again.
                if let Ok(bytes) = serde_json::to_vec(&catalog) {
                    if let Some(folder) = path.parent() {
                        let _ = std::fs::create_dir_all(folder);
                    }
                    let _ = std::fs::write(&path, bytes);
                }
                catalog
            }
        };
        let home = Home::look().map_err(look_failed)?;
        let devices = with_devices(|known| known.devices(&home))?;
        Ok(catalog.notes(&devices))
    })
    .await
}

/// Deletes the results on this PC, and the yes to M-Lab. What M-Lab published
/// stays published.
#[tauri::command]
pub async fn network_forget_speeds() -> Answer<Speeds> {
    work(|| {
        with_results(|results| {
            results.forget();
            results.take_back();
            Ok(Speeds::of(results))
        })
    })
    .await
}

// Firewall and travel mode

#[derive(Serialize)]
pub struct Protection {
    /// False when the service isn't there, so that nothing can be changed.
    ready: bool,
    networks: Vec<Network>,
    rules: Vec<OwnRule>,
    refuses_all: Profiles,
    /// Whether travel mode is on because of Hüter.
    travelling: bool,
    /// Whether lock-down is on because of Hüter.
    locked_down: bool,
}

/// The changes that belong together and are still in place, newest first.
fn in_place(history: &[UndoRecord], wanted: impl Fn(&UndoRecord) -> bool) -> Vec<&UndoRecord> {
    let now = OffsetDateTime::now_utc();
    let mut found: Vec<_> = history.iter().filter(|r| r.can_undo(now) && wanted(r)).collect();
    found.sort_by_key(|record| std::cmp::Reverse(record.applied_at));
    found
}

fn is_travel(record: &UndoRecord) -> bool {
    record.finding_id == TRAVEL
}

fn is_lock_down(record: &UndoRecord) -> bool {
    record.fix_id == LockDown::NAME
}

fn protection() -> Answer<Protection> {
    let pc = hu_firewall::this_pc();
    let failed = |problem: Problem| not_changed(&problem);
    let history = Client.history();
    let made = |wanted: fn(&UndoRecord) -> bool| {
        history.as_ref().is_ok_and(|history| !in_place(history, wanted).is_empty())
    };
    Ok(Protection {
        ready: history.is_ok(),
        networks: pc.networks().map_err(failed)?,
        rules: hu_firewall::own_rules(&pc.rules().map_err(failed)?),
        refuses_all: pc.refuses_all().map_err(failed)?,
        travelling: made(is_travel),
        locked_down: made(is_lock_down),
    })
}

/// Reads the firewall. Needs no administrator rights and changes nothing.
#[tauri::command]
pub async fn network_protection() -> Answer<Protection> {
    work(protection).await
}

fn change(action: &str, params: &impl Serialize, finding: &str) -> Answer<()> {
    let params = serde_json::to_value(params).map_err(|e| e.to_string())?;
    Client.apply(action, params, finding).map(drop).map_err(|problem| not_changed(&problem))
}

/// Takes back every change that belongs together.
fn take_back(wanted: fn(&UndoRecord) -> bool) -> Answer<()> {
    let history = Client.history().map_err(|problem| not_changed(&problem))?;
    let mut result = Ok(());
    for record in in_place(&history, wanted) {
        // One that doesn't work is no reason to leave the others.
        if let Err(problem) = Client.undo(&record.id, false) {
            result = Err(not_changed(&problem));
        }
    }
    result
}

/// Every country that can be blocked.
#[tauri::command]
pub fn network_countries() -> Vec<Country> {
    country::all()
}

/// Blocks an app, a country or a list of addresses.
#[tauri::command]
pub async fn network_block(target: Target) -> Answer<Protection> {
    work(move || {
        change(Block::NAME, &target, "network.block")?;
        if let Target::App { path } = &target {
            with_apps(|known| known.accept(path))?;
        }
        protection()
    })
    .await
}

/// Removes one of Hüter's own rules.
#[tauri::command]
pub async fn network_unblock(key: String) -> Answer<Protection> {
    work(move || {
        change(RemoveRule::NAME, &json!({ "key": key }), "network.block")?;
        protection()
    })
    .await
}

#[tauri::command]
pub async fn network_set_kind(network: String, kind: Kind) -> Answer<Protection> {
    work(move || {
        change(SetKind::NAME, &json!({ "network": network, "kind": kind }), "network.kind")?;
        protection()
    })
    .await
}

#[tauri::command]
pub async fn network_lock_down(on: bool) -> Answer<Protection> {
    work(move || {
        if on {
            change(LockDown::NAME, &Value::Null, "network.lock-down")?;
        } else {
            take_back(is_lock_down)?;
        }
        protection()
    })
    .await
}

/// Travel mode: the networks this PC is on become public, nobody gets in on a
/// public network, and with `safe_dns` names are looked up with Quad9. Ending it
/// puts all of that back.
#[tauri::command]
pub async fn network_travel(on: bool, safe_dns: bool) -> Answer<Protection> {
    work(move || {
        if !on {
            take_back(is_travel)?;
            return protection();
        }
        let networks = hu_firewall::this_pc().networks().map_err(|p| not_changed(&p))?;
        let ids: Vec<_> = networks.into_iter().map(|network| network.id).collect();
        change(TravelMode::NAME, &json!({ "networks": ids }), TRAVEL)?;
        if safe_dns {
            let provider = json!({ "provider": Provider::Quad9 });
            change(hu_dns::UseProvider::NAME, &provider, TRAVEL)
                .map_err(|why| format!("Travel mode is on, but the DNS stayed as it was. {why}"))?;
        }
        protection()
    })
    .await
}

// While the app is open

/// Tells the screen, which shows it at the top.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum News {
    Device { name: Option<String> },
    App { name: String, path: String },
}

/// Watches for outages, new devices and apps that use the network for the first
/// time, for as long as the app is open. It only looks.
pub fn watch<R: Runtime>(app: &AppHandle<R>) {
    const STEP: Duration = Duration::from_secs(20);
    let app = app.clone();
    thread::spawn(move || {
        // The last scheduled test, so that one that fails isn't retried at once.
        let mut tested = None::<std::time::Instant>;
        for step in 0_u32.. {
            let _ = note_outage();
            if tested.is_none_or(|at| at.elapsed() >= Duration::from_secs(3600))
                && scheduled_speed_test(&app.state::<Running>())
            {
                tested = Some(std::time::Instant::now());
            }
            for news in new_apps().unwrap_or_default() {
                let _ = app.emit("network-news", news);
            }
            // Devices sleep, so looking more often finds nothing more.
            if step % 15 == 0
                && let Ok((_, _, new)) = look_around()
            {
                for device in new {
                    let name = device.own_name.or(device.name).or(device.model).or(device.maker);
                    let about = format!("device:{}", device.mac);
                    super::watch::report(&app, about, Level::Notice, new_device(name.as_deref()));
                    let _ = app.emit("network-news", News::Device { name });
                }
            }
            thread::sleep(STEP);
        }
    });
}

/// What the timeline and the pop-up say about a device nobody has seen before.
fn new_device(name: Option<&str>) -> TextRef {
    match name {
        Some(name) => TextRef::new("watch.device.new").with("device", name),
        None => TextRef::new("watch.device.unnamed"),
    }
}

fn note_outage() -> Answer<()> {
    let online = outages::online().map_err(look_failed)?;
    let path = own_file("outages.json")?;
    in_turn(|| {
        let mut log = Log::load(&path).map_err(not_saved)?;
        if log.note(online, OffsetDateTime::now_utc()) {
            log.save(&path).map_err(not_saved)?;
        }
        Ok(())
    })
}

fn new_apps() -> Answer<Vec<News>> {
    let apps = connections::look().map_err(look_failed)?;
    let new = with_apps(|known| known.note(&apps))?;
    Ok(apps
        .into_iter()
        .filter_map(|app| Some((app.name, app.path?)))
        .filter(|(_, path)| new.contains(path))
        .map(|(name, path)| News::App { name, path })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn being_offline_is_said_in_plain_words() {
        for (sentence, what) in [
            (flaws_failed(LookError::NoConnection), "the list of known flaws"),
            (internet_failed(LookError::NoConnection), "what the internet sees"),
            (speed_failed(SpeedError::NoConnection("error sending request".into())), "speed test"),
        ] {
            assert!(sentence.starts_with("Hüter couldn't reach "), "{sentence}");
            assert!(sentence.contains(what), "{sentence}");
            assert!(sentence.ends_with("Check the internet connection and try again."));
            assert!(!sentence.contains("error sending request"), "{sentence}");
        }
    }

    #[test]
    fn a_librarys_own_words_stay_off_the_screen() {
        let words = "expected value at line 1 column 1";
        for sentence in [
            look_failed(LookError::Failed(words.into())),
            flaws_failed(LookError::Failed(words.into())),
            internet_failed(LookError::Failed(words.into())),
            speed_failed(SpeedError::BadAnswer(words.into())),
        ] {
            assert!(!sentence.contains(words), "{sentence}");
        }
    }

    #[test]
    fn a_pc_without_wifi_is_not_called_another_system() {
        for error in [LookError::NoWifi, LookError::WifiServiceStopped, LookError::WifiOff] {
            let sentence = look_failed(error);
            assert!(sentence.contains("Wi-Fi"), "{sentence}");
            assert!(!sentence.contains("only works on Windows"), "{sentence}");
        }
        assert_eq!(
            look_failed(LookError::Unsupported).contains("only works on Windows"),
            !cfg!(windows)
        );
    }

    #[test]
    fn a_new_device_is_put_into_words() {
        let catalog = Catalog::load("en").unwrap();
        let named = catalog.words(&new_device(Some("Kitchen speaker")));
        assert_eq!(named.title, "New on your network: Kitchen speaker");
        let unnamed = catalog.words(&new_device(None));
        assert_eq!(unnamed.title, "A new device is on your network");
        assert!(unnamed.means.contains("Wi-Fi password"));
    }
}

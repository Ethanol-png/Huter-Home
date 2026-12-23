//! Commands for the Router screen. The work is done in `hu-router`.
//!
//! The screen never gets a password or key. It says what the person wants; the
//! settings themselves are put together here and checked again on the router.

mod home;
mod other;
mod store;
mod update;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hu_core::{Catalog, Check, PlainWords, Status, TextRef};
use hu_router::agent::{
    Agent, AgentError, Backup, DEFAULT_SECONDS, HomeDevice, Info, Noticed, Pending, Started,
};
use hu_router::bundle::Bundle;
use hu_router::claim::{AgentPackages, ClaimError, Found, Owner, Pairing, claim, look};
use hu_router::client::{Address, ClientError};
use hu_router::wishes::Wishes;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use zeroize::Zeroizing;

pub use home::*;
pub use other::*;
pub use store::{MemoryStore, OsStore, Store};
pub use update::*;

use crate::answer::{Answer, Problem, work};

/// The words for findings. Other languages come with the app's language menu.
const LANGUAGE: &str = "en";

/// The router this PC knows, and what is under way with it.
pub struct Routers {
    store: Mutex<Arc<dyn Store>>,
    /// Held while something changes, so that two changes can't mix.
    changing: Mutex<()>,
    update: Mutex<Option<Prepared>>,
    first: Mutex<Option<hu_router::firmware::FactoryImage>>,
    profile: Mutex<Option<NewDevice>>,
}

impl Default for Routers {
    fn default() -> Self {
        Self {
            store: Mutex::new(Arc::new(OsStore)),
            changing: Mutex::default(),
            update: Mutex::default(),
            first: Mutex::default(),
            profile: Mutex::default(),
        }
    }
}

impl Routers {
    /// Keeps the login somewhere else. For tests.
    pub fn remember_in(&self, store: impl Store + 'static) {
        *lock(&self.store) = Arc::new(store);
    }

    fn store(&self) -> Arc<dyn Store> {
        lock(&self.store).clone()
    }

    fn pairing(&self) -> Answer<Pairing> {
        self.store()
            .load()?
            .ok_or_else(|| Problem::new("none", "No router is connected to this PC yet."))
    }

    /// The check for the overview. `None` when no router is connected to this
    /// PC, or when that can't be read: people without one shouldn't hear about
    /// it on every start.
    pub fn check(&self) -> Option<Box<dyn Check>> {
        Some(Box::new(RouterCheck(self.store().load().ok()??)))
    }

    fn connect(&self) -> Answer<(Agent, Info)> {
        Ok(self.pairing()?.connect()?)
    }

    /// Waits until this PC reaches the router again, and keeps the change. If
    /// that doesn't happen, the router goes back by itself.
    fn keep(&self, agent: &Agent, started: &Started) -> Answer<()> {
        let now = agent.wait_and_keep(started)?;
        let mut pairing = self.pairing()?;
        if now != pairing.address {
            pairing.address = now;
            self.store().save(&pairing)?;
        }
        Ok(())
    }

    fn use_bundle(&self, agent: &Agent, bundle: &Bundle) -> Answer<()> {
        let started = agent.apply(bundle, DEFAULT_SECONDS)?;
        self.keep(agent, &started)
    }

    /// Runs one change at a time.
    fn change<T>(&self, job: impl FnOnce() -> Answer<T>) -> Answer<T> {
        let _turn = self
            .changing
            .try_lock()
            .map_err(|_| Problem::new("busy", "Another change is still running."))?;
        job()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl From<ClientError> for Problem {
    fn from(error: ClientError) -> Self {
        let code = match error {
            ClientError::NoAnswer(_) => "away",
            ClientError::WrongCertificate => "stranger",
            ClientError::WrongPassword => "password",
            ClientError::NotAtHome(_) | ClientError::BadAddress(_) => "address",
            _ => "router",
        };
        Self::from_error(code, &error)
    }
}

impl From<AgentError> for Problem {
    fn from(error: AgentError) -> Self {
        match error {
            AgentError::Client(error) => error.into(),
            AgentError::Refused(problems) => Self::new("refused", why_refused(&problems)),
            AgentError::NothingToChange => Self::from_error("no-change", &error),
            AgentError::WentBack => Self::from_error("went-back", &error),
            AgentError::Busy => Self::from_error("busy", &error),
            _ => Self::from_error("router", &error),
        }
    }
}

impl From<ClaimError> for Problem {
    fn from(error: ClaimError) -> Self {
        match error {
            ClaimError::Client(error) => error.into(),
            ClaimError::Agent(error) => error.into(),
            ClaimError::ShortPassword | ClaimError::NeedsPassword => {
                Self::from_error("password", &error)
            }
            _ => Self::from_error("router", &error),
        }
    }
}

fn catalog() -> Answer<Catalog> {
    Catalog::load(LANGUAGE).map_err(|error| Problem::from_error("words", &error))
}

/// The router names a place and a code. This finds the sentences for them.
fn why_refused(problems: &[hu_router::bundle::Problem]) -> String {
    let Ok(catalog) = catalog() else { return "The router refused these settings.".to_owned() };
    let mut said: Vec<String> = Vec::new();
    for problem in problems {
        let id = format!("router.bundle.{}", problem.code);
        let id = if catalog.contains(&id) { id } else { "router.bundle.unknown".to_owned() };
        let words = catalog.words(&TextRef::new(id));
        let sentence = format!("{}. {}", words.title, words.means);
        if !said.contains(&sentence) {
            said.push(sentence);
        }
    }
    said.truncate(3);
    said.join(" ")
}

/// What answers at an address.
#[derive(Serialize)]
#[serde(tag = "is", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub enum Seen {
    /// OpenWrt without a password: new, ready to be set up.
    Fresh {
        model: String,
        version: String,
        fingerprint: Option<String>,
    },
    /// OpenWrt that has a password.
    Locked {
        fingerprint: Option<String>,
    },
    /// Some other router. Hüter can still look at its open ports.
    Other,
    Nobody,
}

/// Looks for a router at an address, without a password.
#[tauri::command]
pub async fn router_look(address: String) -> Answer<Seen> {
    work(move || {
        let address: Address = address.trim().parse()?;
        Ok(match look(address)? {
            Found::Fresh { router, fingerprint } => Seen::Fresh {
                model: router.model,
                version: router.version,
                fingerprint: fingerprint.map(|f| f.to_string()),
            },
            Found::Locked { fingerprint } => {
                Seen::Locked { fingerprint: fingerprint.map(|f| f.to_string()) }
            }
            Found::Other => Seen::Other,
            Found::Nobody => Seen::Nobody,
        })
    })
    .await
}

/// The router package that ships with the app. A build without one can manage a
/// router that is set up already, but not set up a new one.
fn packages<R: Runtime>(app: &AppHandle<R>) -> Option<AgentPackages> {
    let own = std::env::var_os("HUETER_ROUTER_PACKAGES").filter(|_| cfg!(debug_assertions));
    let folder = match own {
        Some(folder) => folder.into(),
        None => app.path().resource_dir().ok()?.join("router"),
    };
    AgentPackages::from_folder(&folder).ok()
}

fn this_pc() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "PC".to_owned())
}

/// Puts the Hüter package on a router that runs OpenWrt and connects it to this
/// PC. `password` is the one it has now, or empty; `new_password` is only for a
/// router without one. The fingerprint is the one [`router_look`] showed.
#[tauri::command]
pub async fn router_set_up<R: Runtime>(
    app: AppHandle<R>,
    address: String,
    fingerprint: Option<String>,
    password: String,
    new_password: String,
) -> Answer<Router> {
    let password = Zeroizing::new(password);
    let new_password = Zeroizing::new(new_password);
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let packages = packages(&app).ok_or_else(|| {
                Problem::new("no-package", "This build of the app has no router package in it.")
            })?;
            let address: Address = address.trim().parse()?;
            let known = match fingerprint {
                Some(text) => Some(text.parse().map_err(|_| {
                    Problem::new("router", "The router's certificate can't be read.")
                })?),
                None => None,
            };
            let new_password = (!new_password.is_empty()).then_some(new_password);
            let owner = Owner { password, new_password };
            let (pairing, _) = claim(address, known, &owner, &packages, &this_pc())?;
            routers.store().save(&pairing)
        })?;
        overview(&app)
    })
    .await
}

/// The router as the screen shows it.
#[derive(Serialize)]
#[serde(tag = "at", rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub enum Router {
    /// None is connected to this PC.
    None {
        /// Whether this build can set one up.
        can_set_up: bool,
    },
    /// It is connected, but doesn't answer.
    Away {
        address: String,
        why: Problem,
    },
    Here(Box<Here>),
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Here {
    model: String,
    version: String,
    address: String,
    internet: bool,
    capabilities: hu_router::agent::Capabilities,
    /// Missing on a router whose package is too old for it.
    blocklist: Option<hu_router::agent::Blocklist>,
    ports: Vec<String>,
    findings: Vec<Weak>,
    /// Whether Hüter has set anything up yet.
    set_up: bool,
    wishes: Wishes,
    vpn: Vpn,
    family: Vec<hu_router::bundle::Profile>,
    family_status: Option<hu_router::agent::FamilyStatus>,
    backups: Vec<Backup>,
    /// A change that nobody has kept yet.
    pending: Option<Pending>,
    /// The router took the last change back by itself.
    went_back: bool,
}

/// A weak spot, with its words.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Weak {
    id: String,
    status: Status,
    words: PlainWords,
}

fn status(noticed: &Noticed) -> Status {
    match noticed.risk.as_str() {
        "urgent" => Status::Urgent,
        "info" => Status::Info,
        // Something a newer router package calls by another name.
        _ => Status::Attention,
    }
}

/// Names in the details come from devices and settings. They are only ever
/// shown as text.
fn words(noticed: &Noticed, catalog: &Catalog) -> PlainWords {
    let id = format!("router.{}", noticed.id);
    if !catalog.contains(&id) {
        return catalog.words(&TextRef::new("router.other").with("id", &noticed.id));
    }
    let mut text = TextRef::new(id);
    for (name, value) in noticed.details.as_object().into_iter().flatten() {
        let value = match value {
            serde_json::Value::Array(items) => {
                items.iter().map(readable).collect::<Vec<_>>().join(", ")
            }
            other => readable(other),
        };
        text = text.with(name, value);
    }
    let mut words = catalog.words(&text);
    if noticed.fix.is_none() {
        words.button = None;
    }
    words
}

fn readable(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Object(forward) => {
            let get = |name: &str| forward.get(name).map(readable).unwrap_or_default();
            format!("{} (port {}) leads to {}", get("name"), get("port"), get("to"))
        }
        other => other.to_string(),
    }
}

fn overview<R: Runtime>(app: &AppHandle<R>) -> Answer<Router> {
    let routers = app.state::<Routers>();
    let Some(pairing) = routers.store().load()? else {
        return Ok(Router::None { can_set_up: packages(app).is_some() });
    };
    let read = || -> Answer<Here> {
        let (agent, info) = pairing.connect()?;
        let bundle = agent.bundle()?;
        let catalog = catalog()?;
        let mut findings: Vec<Weak> = agent
            .audit()?
            .iter()
            .map(|f| Weak { id: f.id.clone(), status: status(f), words: words(f, &catalog) })
            .collect();
        findings.sort_by_key(|f| std::cmp::Reverse(f.status));
        Ok(Here {
            address: pairing.address.to_string(),
            findings,
            set_up: bundle.is_some(),
            wishes: Wishes::of(bundle.as_ref(), &info),
            vpn: Vpn::of(bundle.as_ref(), &info),
            family: bundle.as_ref().and_then(|b| b.family.clone()).unwrap_or_default().profiles,
            family_status: info.family,
            backups: agent.backups()?,
            went_back: info.last_change.is_some_and(|c| c.result == "went-back"),
            model: info.board.model,
            version: info.board.version,
            internet: info.internet.up,
            capabilities: info.capabilities,
            blocklist: info.blocklist,
            ports: info.ports,
            pending: info.pending,
        })
    };
    Ok(match read() {
        Ok(here) => Router::Here(Box::new(here)),
        Err(why) => Router::Away { address: pairing.address.to_string(), why },
    })
}

/// Everything about the router, or why it can't be reached. Only reads.
#[tauri::command]
pub async fn router_overview<R: Runtime>(app: AppHandle<R>) -> Answer<Router> {
    work(move || overview(&app)).await
}

/// What the wishes would change, as a list of topics. Changes nothing.
#[tauri::command]
pub async fn router_plan<R: Runtime>(app: AppHandle<R>, wishes: Wishes) -> Answer<Vec<String>> {
    work(move || {
        let (agent, info) = app.state::<Routers>().connect()?;
        let bundle = wishes.into_bundle(agent.bundle()?, &info);
        let mut topics: Vec<String> = Vec::new();
        for change in agent.plan(&bundle)? {
            if !topics.contains(&change.topic) {
                topics.push(change.topic);
            }
        }
        Ok(topics)
    })
    .await
}

/// Uses the wishes. The router saves a backup first, and goes back by itself if
/// this PC can't reach it afterwards.
#[tauri::command]
pub async fn router_apply<R: Runtime>(app: AppHandle<R>, wishes: Wishes) -> Answer<Router> {
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let (agent, info) = routers.connect()?;
            let bundle = wishes.into_bundle(agent.bundle()?, &info);
            routers.use_bundle(&agent, &bundle)
        })?;
        overview(&app)
    })
    .await
}

/// Repairs one weak spot. The router is asked again what it would do, so the
/// screen only sends the name.
#[tauri::command]
pub async fn router_fix<R: Runtime>(app: AppHandle<R>, id: String) -> Answer<Router> {
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let (agent, _) = routers.connect()?;
            let found = agent.audit()?.into_iter().find(|f| f.id == id);
            let fix = found.and_then(|f| f.fix).ok_or_else(|| {
                Problem::new("no-change", "The router says that this is repaired already.")
            })?;
            let bundle = with_fix(agent.bundle()?.unwrap_or_default(), fix)?;
            routers.use_bundle(&agent, &bundle)
        })?;
        overview(&app)
    })
    .await
}

/// Adds a repair to the settings. It may touch filtering and access to the
/// router, and nothing else.
fn with_fix(bundle: Bundle, fix: serde_json::Value) -> Answer<Bundle> {
    let odd = || Problem::new("router", "The router suggested a repair Hüter doesn't know.");
    let mut settings = serde_json::to_value(&bundle).map_err(|_| odd())?;
    for (part, values) in fix.as_object().ok_or_else(odd)? {
        if !["dns", "security"].contains(&part.as_str()) {
            return Err(odd());
        }
        let target = &mut settings[part];
        if target.is_null() {
            *target = serde_json::json!({});
        }
        for (name, value) in values.as_object().ok_or_else(odd)? {
            target[name] = value.clone();
        }
    }
    serde_json::from_value(settings).map_err(|_| odd())
}

/// Goes back to how the router was before one of the last changes. That is a
/// change as well, so it can be undone too.
#[tauri::command]
pub async fn router_go_back<R: Runtime>(app: AppHandle<R>, id: u32) -> Answer<Router> {
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let (agent, _) = routers.connect()?;
            let started = agent.restore(id, DEFAULT_SECONDS)?;
            routers.keep(&agent, &started)
        })?;
        overview(&app)
    })
    .await
}

/// Forgets the router. Its settings stay as they are.
#[tauri::command]
pub async fn router_forget<R: Runtime>(app: AppHandle<R>) -> Answer<Router> {
    work(move || {
        app.state::<Routers>().store().forget()?;
        overview(&app)
    })
    .await
}

/// The router's line on the overview.
struct RouterCheck(Pairing);

impl RouterCheck {
    /// The weak spots, and whether there are devices nobody has claimed.
    fn look(&self) -> Result<Vec<Noticed>, AgentError> {
        let agent = self.0.connect()?.0;
        let mut found = agent.audit()?;
        found.extend(new_devices(&agent.devices()?));
        Ok(found)
    }
}

impl Check for RouterCheck {
    fn id(&self) -> &str {
        "router.settings"
    }

    fn module(&self) -> hu_core::Module {
        hu_core::Module::Router
    }

    fn area(&self) -> hu_core::Area {
        hu_core::Area::Network
    }

    fn run(&self) -> hu_core::Finding {
        let finding = |status, text| {
            hu_core::Finding::new(self.id(), self.module(), self.area(), status, text)
        };
        let Ok(mut found) = self.look() else {
            return finding(Status::Unknown, TextRef::new("router.settings.unknown"));
        };
        found.retain(|f| status(f) >= Status::Attention);
        found.sort_by_key(|f| std::cmp::Reverse(status(f)));
        let Some(worst) = found.first() else {
            return finding(Status::Good, TextRef::new("router.settings.good"));
        };
        let first = catalog().map(|c| words(worst, &c).title).unwrap_or_default();
        let text = TextRef::new("router.settings.look")
            .with("count", found.len().to_string())
            .with("first", format!("{first}."));
        finding(status(worst), text)
    }
}

fn new_devices(devices: &[HomeDevice]) -> Option<Noticed> {
    let count = devices.iter().filter(|d| !d.known).count();
    (count > 0).then(|| Noticed {
        id: "new-devices".to_owned(),
        risk: "attention".to_owned(),
        details: serde_json::json!({ "count": count }),
        fix: None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn nobody() -> Pairing {
        let text = json!({
            "address": "127.0.0.1:9",
            "fingerprint": "00".repeat(32),
            "username": "pc-1",
            "secret": "not a real secret",
        });
        Pairing::from_secret_text(&text.to_string()).unwrap()
    }

    fn noticed(value: serde_json::Value) -> Noticed {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_weak_spot_gets_words_and_only_a_button_if_it_has_a_fix() {
        let catalog = catalog().unwrap();
        let open = noticed(json!({
            "id": "open-door", "risk": "urgent", "details": { "names": ["Allow-LuCI", "x"] },
            "fix": { "security": { "close_open_doors": true } }
        }));
        let shown = words(&open, &catalog);
        assert!(shown.means.contains("Allow-LuCI, x"), "{}", shown.means);
        assert_eq!(shown.button.as_deref(), Some("Close it"));
        assert_eq!(words(&Noticed { fix: None, ..open }, &catalog).button, None);

        let forward = noticed(json!({
            "id": "port-forwards", "risk": "info",
            "details": { "forwards": [{ "name": "Game", "port": "27015", "to": "192.168.1.20" }] }
        }));
        let means = words(&forward, &catalog).means;
        assert!(means.contains("Game (port 27015) leads to 192.168.1.20"), "{means}");

        let news = noticed(json!({ "id": "something-new", "risk": "odd" }));
        assert_eq!(status(&news), Status::Attention);
        assert!(words(&news, &catalog).means.contains("something-new"));
    }

    #[test]
    fn a_fix_changes_filtering_and_access_and_nothing_else() {
        let fixed = with_fix(
            Bundle::default(),
            json!({ "dns": { "provider": "quad9", "force": true }, "security": { "upnp": false } }),
        )
        .unwrap();
        assert!(fixed.dns.unwrap().force);
        assert_eq!(fixed.security.unwrap().upnp, Some(false));

        for odd in [
            json!({ "wifi": { "main": null } }),
            json!({ "vpn": {} }),
            json!({ "security": { "run": "sh" } }),
            json!("security"),
        ] {
            assert!(with_fix(Bundle::default(), odd).is_err());
        }
    }

    #[test]
    fn the_overview_says_unknown_when_there_is_no_answer() {
        assert!(Routers::default().check().is_none_or(|c| c.id() == "router.settings"));

        let routers = Routers::default();
        let store = MemoryStore::default();
        // Nothing listens on this port.
        store.save(&nobody()).unwrap();
        routers.remember_in(store);
        let finding = routers.check().unwrap().run();
        assert_eq!(finding.status, Status::Unknown);
        assert_eq!(finding.text.id, "router.settings.unknown");
    }

    #[test]
    fn devices_nobody_has_claimed_are_pointed_out() {
        let device = |known: bool| -> HomeDevice {
            serde_json::from_value(json!({
                "mac": "02:00:00:00:00:01", "zone": "home", "online": true, "known": known,
                "first_seen": 0, "private_address": false, "paused": false, "paused_by_hand": false,
            }))
            .unwrap()
        };
        assert!(new_devices(&[device(true)]).is_none());
        let found = new_devices(&[device(true), device(false)]).unwrap();
        let shown = words(&found, &catalog().unwrap());
        assert!(shown.means.contains("(1)"), "{}", shown.means);
    }

    #[test]
    fn a_refusal_is_explained_once() {
        let problem = |at: &str, code: &str| hu_router::bundle::Problem {
            at: at.to_owned(),
            code: code.to_owned(),
        };
        let text = why_refused(&[
            problem("wifi.main.password", "wifi-password"),
            problem("wifi.guest.password", "wifi-password"),
            problem("x", "never-heard-of"),
        ]);
        assert_eq!(text.matches("12 to 63 characters").count(), 1);
        assert!(text.contains("doesn't know one of the settings"));
    }
}

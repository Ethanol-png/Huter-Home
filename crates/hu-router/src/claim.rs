//! Setting up a router that just got standard OpenWrt.
//!
//! A fresh OpenWrt router has no password. Claiming it gives it one, installs
//! the Hüter agent, and makes a separate login for this PC, so the main
//! password doesn't have to be stored anywhere.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use hu_crypto::keys::random_array;
use hu_crypto::{CryptoError, login};
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::agent::{Agent, AgentError, Info};
use crate::client::{Address, Client, ClientError, Login};
use crate::device::RouterIdentity;
use crate::tls::Fingerprint;

const MIN_PASSWORD: usize = 12;
const KEY_PATH: &str = "/etc/apk/keys/hueter.pem";
const PACKAGE_PATH: &str = "/tmp/upload.apk";

#[derive(Debug, thiserror::Error)]
pub enum ClaimError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error(transparent)]
    Agent(#[from] AgentError),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error("a router password needs at least {MIN_PASSWORD} characters")]
    ShortPassword,
    #[error("this router has no password yet; choose one")]
    NeedsPassword,
    #[error("OpenWrt {0} is too old for the Hüter agent; update the router first")]
    TooOld(String),
    #[error("the router would not take the new password")]
    PasswordNotSet,
    #[error("the Hüter package could not be installed: {0}")]
    Install(String),
    #[error("the router would not add a login for this PC")]
    PairingRefused,
}

/// The Hüter packages for the router, with the key they are signed with.
#[derive(Debug, Clone)]
pub struct AgentPackages {
    /// Public key in PEM form. The router checks every package against it.
    pub key: String,
    pub agent: Vec<u8>,
    pub web_page: Option<Vec<u8>>,
}

impl AgentPackages {
    /// Reads a folder made by `router/build-packages.sh`.
    pub fn from_folder(folder: &Path) -> io::Result<Self> {
        let find = |name: &str| -> io::Result<Option<Vec<u8>>> {
            for entry in std::fs::read_dir(folder)? {
                let path = entry?.path();
                let file = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if file.starts_with(name) && file.ends_with(".apk") {
                    return std::fs::read(path).map(Some);
                }
            }
            Ok(None)
        };
        Ok(Self {
            key: std::fs::read_to_string(folder.join("hueter.pem"))?,
            agent: find("hueter-agent-")?.ok_or(io::ErrorKind::NotFound)?,
            web_page: find("hueter-webui-")?,
        })
    }
}

/// What this PC keeps to reach the router again. The secret belongs in the
/// system's own password store.
#[derive(Clone)]
pub struct Pairing {
    pub address: Address,
    pub fingerprint: Fingerprint,
    pub login: Login,
}

impl Pairing {
    pub fn connect(&self) -> Result<(Agent, Info), AgentError> {
        Agent::connect(Client::new(self.address, self.login.clone(), Some(self.fingerprint))?)
    }

    /// Logs in with the router's main password, for the few things that this
    /// PC's own login may not do.
    pub fn owner(&self, password: &str) -> Result<Client, ClientError> {
        let login = Login::new("root", password);
        let client = Client::new(self.address, login, Some(self.fingerprint))?;
        client.log_in()?;
        Ok(client)
    }
}

/// As text for the system's password store. It contains the secret.
#[derive(Deserialize, serde::Serialize)]
struct SavedPairing {
    address: String,
    fingerprint: Fingerprint,
    username: String,
    secret: Zeroizing<String>,
}

impl Pairing {
    pub fn to_secret_text(&self) -> Zeroizing<String> {
        let saved = SavedPairing {
            address: self.address.to_string(),
            fingerprint: self.fingerprint,
            username: self.login.username.clone(),
            secret: self.login.password.clone(),
        };
        Zeroizing::new(json!(saved).to_string())
    }

    /// `None` when the text is not a pairing.
    pub fn from_secret_text(text: &str) -> Option<Self> {
        let saved: SavedPairing = serde_json::from_str(text).ok()?;
        Some(Self {
            address: saved.address.parse().ok()?,
            fingerprint: saved.fingerprint,
            login: Login::new(saved.username, &**saved.secret),
        })
    }
}

impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pairing")
            .field("address", &self.address)
            .field("fingerprint", &self.fingerprint)
            .field("username", &self.login.username)
            .finish()
    }
}

/// What answers at an address, before anybody logs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// OpenWrt that nobody has set a password for yet.
    Fresh {
        router: RouterIdentity,
        fingerprint: Option<Fingerprint>,
    },
    /// OpenWrt with a password.
    Locked {
        fingerprint: Option<Fingerprint>,
    },
    /// Something else, or an OpenWrt without a web page.
    Other,
    Nobody,
}

/// Looks without a password. Only a fresh OpenWrt lets anybody in like that.
pub fn look(address: Address) -> Result<Found, ClientError> {
    let client = Client::new(address, Login::new("root", ""), None)?;
    match client.log_in() {
        Ok(()) => {
            let router = identify(&client)?;
            Ok(Found::Fresh { router, fingerprint: client.fingerprint() })
        }
        Err(ClientError::WrongPassword | ClientError::NotAllowed) => {
            Ok(Found::Locked { fingerprint: client.fingerprint() })
        }
        // It speaks HTTPS, or did something on the port, but not OpenWrt's way.
        Err(_) if client.fingerprint().is_some() => Ok(Found::Other),
        Err(_) => Ok(Found::Nobody),
    }
}

/// Asks a router that runs OpenWrt, with or without the agent, what it is.
pub fn identify(client: &Client) -> Result<RouterIdentity, ClientError> {
    #[derive(Deserialize)]
    struct Board {
        board_name: String,
        model: String,
        #[serde(default)]
        rootfs_type: String,
        release: BoardRelease,
    }
    #[derive(Deserialize)]
    struct BoardRelease {
        target: String,
        version: String,
        revision: String,
    }
    let board: Board = client.call("system", "board", json!({}))?;
    let efi = client.call::<Info>("hueter", "info", json!({})).ok().map(|info| info.board.efi);
    Ok(RouterIdentity {
        board: board.board_name,
        model: board.model,
        target: board.release.target,
        version: board.release.version,
        revision: board.release.revision,
        filesystem: board.rootfs_type,
        efi,
    })
}

/// How to get in, and what to do about the main password.
#[derive(Debug, Clone, Default)]
pub struct Owner {
    /// The main password now. Empty on a fresh router.
    pub password: Zeroizing<String>,
    /// The password to set. Needed when there is none yet.
    pub new_password: Option<Zeroizing<String>>,
}

/// Claims the router. `label` is this PC's name, shown in the list of apps
/// that may manage the router.
pub fn claim(
    address: Address,
    known: Option<Fingerprint>,
    owner: &Owner,
    packages: &AgentPackages,
    label: &str,
) -> Result<(Pairing, Info), ClaimError> {
    match &owner.new_password {
        Some(new) if new.chars().count() < MIN_PASSWORD => return Err(ClaimError::ShortPassword),
        None if owner.password.is_empty() => return Err(ClaimError::NeedsPassword),
        _ => {}
    }

    let mut root = Client::new(address, Login::new("root", &**owner.password), known)?;
    root.log_in()?;
    let identity = identify(&root)?;
    // Older versions use another package format.
    if !at_least(&identity.version, (25, 12)) {
        return Err(ClaimError::TooOld(identity.version));
    }

    // First of all the password. Until it is set, everybody at home is owner.
    if let Some(new) = &owner.new_password {
        set_password(&root, new)?;
        root = root.with_login(Login::new("root", &***new))?;
        root.log_in()?;
    }

    install(&root, packages)?;
    let pairing = pair(&root, label)?;
    let (_, info) = pairing.connect()?;
    Ok((pairing, info))
}

fn set_password(root: &Client, new: &str) -> Result<(), ClaimError> {
    #[derive(Deserialize)]
    struct Reply {
        result: bool,
    }
    let args = json!({ "username": "root", "password": new });
    let reply: Reply = root.call("luci", "setPassword", args)?;
    if reply.result { Ok(()) } else { Err(ClaimError::PasswordNotSet) }
}

/// Installs or updates Hüter's packages with a session of the owner.
pub fn install(root: &Client, packages: &AgentPackages) -> Result<(), ClaimError> {
    let args = json!({ "path": KEY_PATH, "data": packages.key, "mode": 0o644 });
    root.call::<Value>("file", "write", args)?;

    let all =
        [("hueter-agent", Some(&packages.agent)), ("hueter-webui", packages.web_page.as_ref())];
    for (name, package) in all.into_iter().filter_map(|(n, p)| p.map(|p| (n, p))) {
        let size = package.len() as u64;
        root.upload(std::io::Cursor::new(package.clone()), size, PACKAGE_PATH)?;
        let done = root
            // The package has all it needs. Without this the router first asks
            // OpenWrt's server for eight lists, and a fresh router often has
            // no internet yet.
            .exec("/usr/libexec/package-manager-call", &["install", PACKAGE_PATH, "--no-network"])
            .map_err(|e| ClaimError::Install(e.to_string()))?;
        let answer: Value = serde_json::from_str(&done.stdout).unwrap_or_default();
        if done.code != 0 || answer["code"].as_i64() != Some(0) {
            let why = answer["stderr"].as_str().unwrap_or(&done.stderr).trim().to_owned();
            return Err(ClaimError::Install(why));
        }
        if name == "hueter-agent" {
            wait_for_agent(root, Duration::from_secs(40))?;
        }
        // A copy that survives firmware updates.
        root.call::<Value>("hueter", "keep_package", json!({ "name": name }))?;
    }
    Ok(())
}

/// The router loads the new agent a few seconds after it is installed.
pub(crate) fn wait_for_agent(root: &Client, limit: Duration) -> Result<(), ClientError> {
    let give_up = Instant::now() + limit;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        match root.call::<Info>("hueter", "info", json!({})) {
            Ok(_) => return Ok(()),
            Err(e) if Instant::now() > give_up => return Err(e),
            Err(_) => {}
        }
    }
}

/// Makes a login for this PC that can use the agent and nothing else.
pub fn pair(root: &Client, label: &str) -> Result<Pairing, ClaimError> {
    #[derive(Deserialize)]
    struct Reply {
        #[serde(default)]
        paired: bool,
    }
    let username = format!("hueter-{:08x}", u32::from_be_bytes(random_array()?));
    let secret = login::random_secret()?;
    let hash = login::hash_random_secret(&secret)?;

    let label: String = label.chars().filter(|c| !c.is_control()).take(20).collect();
    let args = json!({ "username": username, "password_hash": hash, "label": label });
    let reply: Reply = root.call("hueter", "pair", args)?;
    let fingerprint = root.fingerprint().ok_or(ClaimError::PairingRefused)?;
    if !reply.paired {
        return Err(ClaimError::PairingRefused);
    }
    Ok(Pairing {
        address: root.address(),
        fingerprint,
        login: Login::new(username, secret.as_str()),
    })
}

/// Compares `25.12.7` with `(25, 12)`. Snapshots are always new enough.
fn at_least(version: &str, wanted: (u32, u32)) -> bool {
    if version == "SNAPSHOT" {
        return true;
    }
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(year), Some(month)) => (year, month) >= wanted,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_versions_can_run_the_agent() {
        for v in ["25.12.0", "25.12.7", "26.06.1", "25.12-SNAPSHOT", "SNAPSHOT"] {
            assert!(at_least(v, (25, 12)), "{v}");
        }
        for v in ["24.10.8", "19.07.10", "", "vendor-1.2"] {
            assert!(!at_least(v, (25, 12)), "{v}");
        }
    }

    #[test]
    fn a_pairing_can_be_stored_and_does_not_leak_into_logs() {
        let pairing = Pairing {
            address: "192.168.1.1".parse().unwrap(),
            fingerprint: "ab".repeat(32).parse().unwrap(),
            login: Login::new("hueter-00000001", "very-secret"),
        };
        let back = Pairing::from_secret_text(&pairing.to_secret_text()).unwrap();
        assert_eq!(back.address, pairing.address);
        assert_eq!(*back.login.password, "very-secret");
        assert!(!format!("{back:?}").contains("very-secret"));
        assert!(Pairing::from_secret_text("{}").is_none());
    }

    #[test]
    fn a_weak_or_missing_password_stops_before_anything_is_sent() {
        let address = Address::new("192.168.255.254".parse().unwrap()).unwrap();
        let packages = AgentPackages { key: String::new(), agent: vec![], web_page: None };
        let none = claim(address, None, &Owner::default(), &packages, "PC");
        assert!(matches!(none, Err(ClaimError::NeedsPassword)));
        let short = Owner { new_password: Some("short".to_owned().into()), ..Default::default() };
        let short = claim(address, None, &short, &packages, "PC");
        assert!(matches!(short, Err(ClaimError::ShortPassword)));
    }
}

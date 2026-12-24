//! The devices at home, and the home VPN.

use std::net::Ipv4Addr;

use hu_router::agent::{Bedtime, BedtimeChange, DeviceChange, HomeDevice, Info};
use hu_router::bundle::{self, Bundle, Family, Profile};
use hu_router::vpn::{DeviceProfile, RouterSide, Through, VpnError, add_device};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use zeroize::Zeroizing;

use super::{Router, Routers, lock, overview};
use crate::answer::{Answer, Problem, work};
use crate::modules::drive::dialog;

/// Every device the router has seen. Only reads.
#[tauri::command]
pub async fn router_devices<R: Runtime>(app: AppHandle<R>) -> Answer<Vec<HomeDevice>> {
    work(move || devices(&app)).await
}

fn devices<R: Runtime>(app: &AppHandle<R>) -> Answer<Vec<HomeDevice>> {
    let mut devices = app.state::<Routers>().connect()?.0.devices()?;
    // New ones first, then those that are here.
    devices.sort_by_key(|d| (d.known, !d.online, d.name.clone().or(d.host.clone())));
    Ok(devices)
}

/// What to change about one device. Everything left out stays.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "bindings",
    ts(export, export_to = "router/", rename = "DeviceChange", optional_fields)
)]
pub struct Wanted {
    mac: String,
    name: Option<String>,
    known: Option<bool>,
    paused: Option<bool>,
    bedtime: Option<Night>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
enum Night {
    Set(Bedtime),
    Off,
}

/// Renames, pauses or resumes a device, or sets its bedtime. Works at once and
/// disturbs nobody else, so it needs no backup: the opposite click undoes it.
#[tauri::command]
pub async fn router_device_change<R: Runtime>(
    app: AppHandle<R>,
    change: Wanted,
) -> Answer<Vec<HomeDevice>> {
    work(move || {
        let bedtime = change.bedtime.map(|night| match night {
            Night::Set(bedtime) => BedtimeChange::Set(bedtime),
            Night::Off => BedtimeChange::Remove,
        });
        let Wanted { mac, name, known, paused, .. } = change;
        let wanted = DeviceChange { mac, name, known, paused, bedtime };
        app.state::<Routers>().connect()?.0.set_device(&wanted)?;
        devices(&app)
    })
    .await
}

/// The home VPN, without its keys.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Vpn {
    /// Whether the router can do it, and can be reached from outside.
    can: VpnState,
    devices: Vec<VpnDevice>,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
enum VpnState {
    Ready,
    /// The router has no WireGuard.
    NoWireguard,
    /// The provider shares one internet address between several homes, or there
    /// is another router in front of this one.
    NotReachable,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
struct VpnDevice {
    name: String,
    address: Ipv4Addr,
}

impl Vpn {
    pub(super) fn of(bundle: Option<&Bundle>, info: &Info) -> Self {
        let public = info.internet.address.as_deref().and_then(|a| a.parse().ok());
        let can = match (info.capabilities.wireguard, public) {
            (false, _) => VpnState::NoWireguard,
            (true, Some(ip)) if is_public(ip) => VpnState::Ready,
            (true, _) => VpnState::NotReachable,
        };
        let peers = bundle.and_then(|b| b.vpn.as_ref()).map(|v| v.peers.as_slice());
        let devices = peers
            .unwrap_or_default()
            .iter()
            .map(|p| VpnDevice { name: p.name.clone(), address: p.address })
            .collect();
        Self { can, devices }
    }
}

fn is_public(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let shared = a == 100 && (64..128).contains(&b);
    !(shared || ip.is_private() || ip.is_link_local() || ip.is_loopback() || ip.is_unspecified())
}

impl From<VpnError> for Problem {
    fn from(error: VpnError) -> Self {
        Self::from_error("vpn", &error)
    }
}

/// A new device's settings, for as long as its QR code is on the screen.
pub(super) struct NewDevice {
    name: String,
    profile: DeviceProfile,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/", rename = "VpnAdded"))]
pub struct Added {
    /// Contains the device's private key. The screen shows it once.
    qr_svg: String,
    router: Router,
}

/// Sets who can't open which kinds of sites. An empty list takes it all away.
#[tauri::command]
pub async fn router_family<R: Runtime>(
    app: AppHandle<R>,
    profiles: Vec<Profile>,
) -> Answer<Router> {
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let (agent, _) = routers.connect()?;
            let mut bundle = agent.bundle()?.unwrap_or_default();
            bundle.family = (!profiles.is_empty()).then_some(Family { profiles });
            routers.use_bundle(&agent, &bundle)
        })?;
        overview(&app)
    })
    .await
}

/// Has the router install WireGuard, which restarts its networks. It needs the
/// main password, because this PC's own login may not install anything.
#[tauri::command]
pub async fn router_vpn_setup<R: Runtime>(app: AppHandle<R>, password: String) -> Answer<Router> {
    let password = Zeroizing::new(password);
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let owner = routers.pairing()?.owner(&password)?;
            let (agent, _) = routers.connect()?;
            Ok(agent.add_vpn(&owner)?)
        })?;
        overview(&app)
    })
    .await
}

/// Adds a phone or PC to the home VPN and returns a QR code for it. `host` is
/// where home is on the internet; empty for the address the router has now.
#[tauri::command]
pub async fn router_vpn_add<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    host: String,
    everything: bool,
) -> Answer<Added> {
    work(move || {
        let routers = app.state::<Routers>();
        let new = routers.change(|| {
            let (agent, mut info) = routers.connect()?;
            let mut bundle = agent.bundle()?.unwrap_or_default();
            let host = match (host.trim(), &info.internet.address) {
                ("", Some(address)) => address.clone(),
                ("", None) => {
                    return Err(Problem::new(
                        "vpn",
                        "The router has no internet address right now.",
                    ));
                }
                (host, _) => host.to_owned(),
            };
            if bundle.vpn.is_none() {
                // The router makes its own key when the VPN is turned on, and
                // the new device needs the public half.
                bundle.vpn = Some(bundle::Vpn {
                    address: "10.90.0.1/24".to_owned(),
                    port: 51820,
                    peers: Vec::new(),
                });
                routers.use_bundle(&agent, &bundle)?;
                info = agent.info()?;
            }
            let odd = || Problem::new("vpn", "The router's VPN didn't start.");
            let side = RouterSide {
                public_key: &info.vpn_public_key.ok_or_else(odd)?,
                host: &host,
                home: &info.lan.ok_or_else(odd)?,
            };
            let through = if everything { Through::Everything } else { Through::HomeOnly };
            let profile =
                add_device(bundle.vpn.as_mut().ok_or_else(odd)?, name.trim(), &side, through)?;
            routers.use_bundle(&agent, &bundle)?;
            Ok(NewDevice { name, profile })
        })?;
        let qr_svg = new.profile.qr_svg()?.to_string();
        *lock(&routers.profile) = Some(new);
        Ok(Added { qr_svg, router: overview(&app)? })
    })
    .await
}

/// Saves the settings of the device that was added last, for a PC that can't
/// scan. With `save` off, forgets them.
#[tauri::command]
pub async fn router_vpn_save<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
    save: bool,
) -> Answer<bool> {
    let name = match &*lock(&app.state::<Routers>().profile) {
        Some(new) if save => file_name(&new.name),
        _ => String::new(),
    };
    if name.is_empty() {
        *lock(&app.state::<Routers>().profile) = None;
        return Ok(false);
    }
    let picked = dialog(&window)
        .set_title("Save the VPN settings")
        .set_file_name(format!("{name}.conf"))
        .save_file()
        .await;
    let Some(picked) = picked else { return Ok(false) };
    work(move || {
        let routers = app.state::<Routers>();
        let profile = lock(&routers.profile);
        let Some(new) = &*profile else { return Ok(false) };
        super::write_private(picked.path(), new.profile.config.as_bytes())?;
        Ok(true)
    })
    .await
}

/// WireGuard takes the file's name as the name of the connection, and allows
/// only 15 plain letters.
fn file_name(name: &str) -> String {
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).take(15).collect();
    if plain.is_empty() { "home".to_owned() } else { plain }
}

/// Takes a device out of the VPN. Its settings stop working.
#[tauri::command]
pub async fn router_vpn_remove<R: Runtime>(app: AppHandle<R>, address: Ipv4Addr) -> Answer<Router> {
    work(move || {
        let routers = app.state::<Routers>();
        routers.change(|| {
            let (agent, _) = routers.connect()?;
            let mut bundle = agent.bundle()?.unwrap_or_default();
            if let Some(vpn) = &mut bundle.vpn {
                vpn.peers.retain(|p| p.address != address);
                // Without devices there is no reason to keep a port open.
                if vpn.peers.is_empty() {
                    bundle.vpn = None;
                }
            }
            routers.use_bundle(&agent, &bundle)
        })?;
        overview(&app)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_addresses_can_be_reached_from_outside() {
        for ip in ["203.0.113.7", "100.63.0.1", "100.128.0.1", "9.9.9.9"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["192.168.178.20", "10.0.0.2", "100.64.0.1", "100.127.255.1", "0.0.0.0"] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn a_name_becomes_a_file_name_wireguard_takes() {
        assert_eq!(file_name("Sam's phone"), "Samsphone");
        assert_eq!(file_name("../../x"), "x");
        assert_eq!(file_name("Ä"), "home");
        assert_eq!(file_name("a very long name for a phone").len(), 15);
    }
}

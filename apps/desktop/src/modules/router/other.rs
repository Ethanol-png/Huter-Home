//! Routers without Hüter: open ports, and the status of a FRITZ!Box.

use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

use hu_router::client::Login;
use hu_router::other::SoapError;
use hu_router::other::fritzbox::{self, Status};
use hu_router::other::upnp::{Gateway, Opening, UpnpError, find};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use zeroize::Zeroizing;

use super::Routers;
use crate::answer::{Answer, Problem, work};

/// How long routers get to answer.
const WAIT: Duration = Duration::from_secs(3);

impl From<UpnpError> for Problem {
    fn from(error: UpnpError) -> Self {
        match error {
            // Its own words are a number from Windows.
            UpnpError::Network(_) => Self::new(
                "ports",
                "Hüter couldn't reach your router. Check that this PC is connected to your home network and try again.",
            ),
            other => Self::from_error("ports", &other),
        }
    }
}

impl From<SoapError> for Problem {
    fn from(error: SoapError) -> Self {
        let code = match error {
            SoapError::NeedsLogin | SoapError::WrongPassword => "password",
            SoapError::NoAnswer(_) => "away",
            _ => "router",
        };
        Self::from_error(code, &error)
    }
}

fn file<R: Runtime>(app: &AppHandle<R>, name: &str) -> Answer<PathBuf> {
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|_| Problem::new("file", "This user has no folder for the app's files."))?;
    Ok(folder.join("router").join(name))
}

/// Writes a file that only this user can read, whole or not at all.
pub(super) fn write_private(path: &std::path::Path, data: &[u8]) -> Answer<()> {
    use std::io::Write;
    let write = || -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut to = options.open(&new)?;
        to.write_all(data)?;
        to.sync_all()?;
        std::fs::rename(new, path)
    };
    write().map_err(|error| Problem::from_error("file", &error))
}

/// The ports that were closed here, so they can be opened again.
fn closed<R: Runtime>(app: &AppHandle<R>) -> Answer<Vec<Opening>> {
    match std::fs::read(file(app, "closed-ports.json")?) {
        Ok(text) => serde_json::from_slice(&text)
            .map_err(|_| Problem::new("file", "The list of closed ports is damaged.")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(Problem::from_error("file", &error)),
    }
}

fn remember<R: Runtime>(app: &AppHandle<R>, all: &[Opening]) -> Answer<()> {
    let text = serde_json::to_vec_pretty(all)
        .map_err(|_| Problem::new("file", "The list of closed ports can't be written."))?;
    write_private(&file(app, "closed-ports.json")?, &text)
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
pub struct Ports {
    /// The routers that open ports on request. Empty when none offers that.
    routers: Vec<Doors>,
    closed: Vec<Opening>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "router/"))]
struct Doors {
    address: IpAddr,
    name: String,
    open: Vec<Opening>,
}

fn ports<R: Runtime>(app: &AppHandle<R>) -> Answer<Ports> {
    let mut routers = Vec::new();
    for gateway in find(None, WAIT)? {
        routers.push(Doors {
            address: gateway.address,
            name: format!("{} {}", gateway.maker, gateway.model).trim().to_owned(),
            open: gateway.openings()?,
        });
    }
    Ok(Ports { routers, closed: closed(app)? })
}

/// Lists the ports that programs at home opened to the internet. Only reads.
#[tauri::command]
pub async fn router_ports<R: Runtime>(app: AppHandle<R>) -> Answer<Ports> {
    work(move || ports(&app)).await
}

fn gateway(address: IpAddr) -> Answer<Gateway> {
    let only = match address {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    };
    find(only, WAIT)?
        .into_iter()
        .find(|g| g.address == address)
        .ok_or_else(|| Problem::new("away", "The router doesn't answer any more."))
}

/// Closes one port. It is written down first, so it can be opened again.
#[tauri::command]
pub async fn router_port_close<R: Runtime>(
    app: AppHandle<R>,
    router: IpAddr,
    port: u16,
    protocol: String,
) -> Answer<Ports> {
    work(move || {
        app.state::<Routers>().change(|| {
            let gateway = gateway(router)?;
            let opening = gateway
                .openings()?
                .into_iter()
                .find(|o| o.port == port && o.protocol == protocol)
                .ok_or_else(|| Problem::new("no-change", "This port is closed already."))?;
            let mut all = closed(&app)?;
            all.retain(|o| (o.port, &o.protocol) != (port, &protocol));
            all.push(opening.clone());
            gateway.close(&opening, |_| {
                remember(&app, &all).map_err(|_| std::io::Error::other("not saved"))
            })?;
            Ok(())
        })?;
        ports(&app)
    })
    .await
}

/// Opens a port again that was closed here.
#[tauri::command]
pub async fn router_port_reopen<R: Runtime>(
    app: AppHandle<R>,
    port: u16,
    protocol: String,
) -> Answer<Ports> {
    work(move || {
        app.state::<Routers>().change(|| {
            let mut all = closed(&app)?;
            let at = all
                .iter()
                .position(|o| o.port == port && o.protocol == protocol)
                .ok_or_else(|| Problem::new("ports", "Hüter hasn't closed this port."))?;
            let gateways = find(None, WAIT)?;
            let gateway = gateways
                .first()
                .ok_or_else(|| Problem::new("away", "No router opens ports on request here."))?;
            gateway.reopen(&all[at])?;
            all.remove(at);
            remember(&app, &all)
        })?;
        ports(&app)
    })
    .await
}

/// Reads the status of a FRITZ!Box. The password is tried once, over an
/// encrypted connection, and not stored.
#[tauri::command]
pub async fn router_fritzbox<R: Runtime>(
    app: AppHandle<R>,
    address: IpAddr,
    user: String,
    password: String,
) -> Answer<Status> {
    let password = Zeroizing::new(password);
    work(move || {
        let known = file(&app, &format!("fritzbox-{}.txt", address.to_string().replace(':', "-")))?;
        let before = std::fs::read_to_string(&known).ok().and_then(|t| t.trim().parse().ok());
        let (status, seen) =
            fritzbox::status(address, &Login::new(user, password.as_str()), before)?;
        // The first certificate is remembered, and another one is refused.
        if let Some(seen) = seen
            && before.is_none()
        {
            write_private(&known, seen.to_string().as_bytes())?;
        }
        Ok(status)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{Problem, UpnpError};

    #[test]
    fn a_home_network_that_fails_is_said_in_plain_words() {
        let error = UpnpError::Network(std::io::Error::from_raw_os_error(10051));
        let problem = Problem::from(error);
        assert!(problem.text.starts_with("Hüter couldn't reach your router."), "{}", problem.text);
        assert!(!problem.text.contains("10051"), "{}", problem.text);
    }
}

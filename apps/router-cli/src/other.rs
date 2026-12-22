//! Routers without Hüter: the ports list and the FRITZ!Box status.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use hu_router::client::Login;
use hu_router::other::fritzbox::{self, WifiProtection};
use hu_router::other::upnp::{Gateway, Opening, find};

use crate::{ask, print_json, saved};

#[derive(Subcommand)]
pub enum Ports {
    /// List the open ports.
    List {
        /// The router's address, if it isn't found by itself.
        #[arg(long)]
        router: Option<Ipv4Addr>,
    },
    /// Close one port. It can be opened again with `reopen`.
    Close {
        port: u16,
        #[arg(value_parser = ["tcp", "udp"])]
        protocol: String,
        #[arg(long)]
        router: Option<Ipv4Addr>,
    },
    /// Open a port again that was closed here.
    Reopen {
        port: u16,
        #[arg(value_parser = ["tcp", "udp"])]
        protocol: String,
        #[arg(long)]
        router: Option<Ipv4Addr>,
    },
}

pub fn ports(command: Ports, json: bool, say: &ask::Ask) -> Result<()> {
    match command {
        Ports::List { router } => {
            let gateways = find(router, Duration::from_secs(3))?;
            if gateways.is_empty() {
                println!("No router offers UPnP here. Devices can't open ports by themselves.");
                return Ok(());
            }
            for gateway in gateways {
                let openings = gateway.openings()?;
                if json {
                    print_json(&openings)?;
                    continue;
                }
                println!("{} {} at {}: UPnP is on", gateway.maker, gateway.model, gateway.address);
                for o in &openings {
                    let state = if o.on { "" } else { "  (off)" };
                    println!(
                        "  {:>5}/{:<3} -> {}:{}  {:?}{state}",
                        o.port,
                        o.protocol.to_lowercase(),
                        o.device,
                        o.device_port,
                        o.name
                    );
                }
                println!("  {} open.", openings.len());
            }
            Ok(())
        }
        Ports::Close { port, protocol, router } => {
            let (gateway, opening) = pick(router, port, &protocol)?;
            println!("{:?} on {} can be reached from the internet.", opening.name, opening.device);
            say.go_ahead("Close this port?")?;
            gateway.close(&opening, |o| remember(o).map_err(std::io::Error::other))?;
            println!("Closed. To open it again: hueter-router ports reopen {port} {protocol}");
            println!("A program can ask again. To stop that, switch UPnP off in the router.");
            Ok(())
        }
        Ports::Reopen { port, protocol, router } => {
            let mut closed = remembered()?;
            let at = closed
                .iter()
                .rposition(|o| o.port == port && o.protocol.eq_ignore_ascii_case(&protocol))
                .context("this tool has not closed that port")?;
            let gateways = find(router, Duration::from_secs(3))?;
            let gateway = gateways.first().context("no router offers UPnP here")?;
            say.go_ahead(&format!("Open port {port} to {} again?", closed[at].device))?;
            gateway.reopen(&closed[at])?;
            closed.remove(at);
            save(&closed)?;
            println!("Open again.");
            Ok(())
        }
    }
}

fn pick(router: Option<Ipv4Addr>, port: u16, protocol: &str) -> Result<(Gateway, Opening)> {
    for gateway in find(router, Duration::from_secs(3))? {
        let found = gateway
            .openings()?
            .into_iter()
            .find(|o| o.port == port && o.protocol.eq_ignore_ascii_case(protocol));
        if let Some(opening) = found {
            return Ok((gateway, opening));
        }
    }
    bail!("port {port}/{protocol} is not open")
}

fn file() -> Result<PathBuf> {
    Ok(saved::folder()?.join("closed-ports.json"))
}

fn remembered() -> Result<Vec<Opening>> {
    match std::fs::read(file()?) {
        Ok(text) => serde_json::from_slice(&text).context("the list of closed ports is damaged"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn remember(opening: &Opening) -> Result<()> {
    let mut all = remembered()?;
    all.push(opening.clone());
    save(&all)
}

fn save(all: &[Opening]) -> Result<()> {
    saved::write_private(&file()?, &serde_json::to_vec_pretty(all)?)
}

pub fn fritzbox(address: IpAddr, user: &str, json: bool, say: &ask::Ask) -> Result<()> {
    let known = saved::folder()?.join(format!("fritzbox-{address}.txt"));
    let fingerprint = std::fs::read_to_string(&known).ok().and_then(|t| t.trim().parse().ok());
    let password = say.password("The FRITZ!Box password")?;
    let (status, seen) = fritzbox::status(address, &Login::new(user, &**password), fingerprint)?;
    if let Some(seen) = seen {
        saved::write_private(&known, seen.to_string().as_bytes())?;
    }
    if json {
        return print_json(&status);
    }
    let answer = |value: Option<bool>| match value {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    println!("Model:               {}", status.model);
    println!("Version:             {}", status.version.as_deref().unwrap_or("unknown"));
    println!("Update ready:        {}", answer(status.update_ready));
    println!("Open to internet:    {}", answer(status.open_to_internet));
    println!("Devices open ports:  {}", answer(status.upnp));
    for w in status.wifi {
        let protection = match w.security {
            WifiProtection::None => "no password",
            WifiProtection::Outdated => "outdated protection",
            WifiProtection::Good => "well protected",
            WifiProtection::Unknown => "protection unknown",
        };
        println!("Wi-Fi {:?}: {}, {protection}", w.name, if w.on { "on" } else { "off" });
    }
    Ok(())
}

//! Hüter Router on the command line.
//!
//! A thin wrapper around `hu-router`: standard OpenWrt stays standard, and this
//! tool talks to it. Every change says what it will do first, asks, and can be
//! undone.

mod ask;
mod firmware;
mod other;
mod saved;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use hu_router::agent::{
    Agent, Backup, Bedtime, BedtimeChange, Change, DEFAULT_SECONDS, DeviceChange, Info, Started,
};
use hu_router::bundle::{Bundle, Vpn};
use hu_router::claim::{AgentPackages, Owner, claim, identify, install};
use hu_router::client::{Address, Client, Login};
use hu_router::vpn::{RouterSide, Through, add_device};
use serde_json::Value;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(name = "hueter-router", version, about)]
struct Cli {
    /// Answer yes to every question except the one before flashing.
    #[arg(long, global = true)]
    yes: bool,
    /// Print the router's answer as JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set up a router that runs OpenWrt, and connect it to this PC.
    Claim {
        #[arg(default_value = "192.168.1.1")]
        address: Address,
        /// Folder with the Hüter packages and `hueter.pem`.
        #[arg(long, value_name = "FOLDER")]
        packages: PathBuf,
        /// Also change the main password of a router that has one.
        #[arg(long)]
        new_password: bool,
    },
    /// What the router is, and what it can do.
    Info,
    /// Look for weak spots. Changes nothing.
    Check,
    /// Print the settings Hüter keeps on the router.
    Settings,
    /// Show what a settings file would change. Changes nothing.
    Plan { file: PathBuf },
    /// Use a settings file. The router goes back by itself if this PC can't
    /// reach it any more.
    Apply {
        file: PathBuf,
        /// How long the router waits before it goes back.
        #[arg(long, default_value_t = DEFAULT_SECONDS)]
        seconds: u32,
    },
    /// List the backups on the router.
    Backups,
    /// Go back to how it was before the last change, or to one backup.
    Undo { id: Option<u32> },
    /// List the devices at home.
    Devices,
    /// Change one device.
    Device {
        mac: String,
        #[arg(long)]
        name: Option<String>,
        /// "That one is mine."
        #[arg(long)]
        known: Option<bool>,
        #[arg(long, conflicts_with = "resume")]
        pause: bool,
        #[arg(long)]
        resume: bool,
        /// No internet at night, such as `21:00-07:00`, or `off`.
        #[arg(long, value_name = "FROM-TO")]
        bedtime: Option<String>,
        /// The evenings it counts for.
        #[arg(long, value_delimiter = ',', default_value = "sun,mon,tue,wed,thu,fri,sat")]
        days: Vec<String>,
    },
    /// Add a phone or laptop to the home VPN.
    AddPhone {
        name: String,
        /// The address of your home on the internet. Found by itself if left out.
        #[arg(long)]
        host: Option<String>,
        /// Only reach home, and leave other traffic alone.
        #[arg(long)]
        home_only: bool,
        /// Save the QR code as an SVG picture as well.
        #[arg(long, value_name = "FILE")]
        qr: Option<PathBuf>,
    },
    /// Check and install OpenWrt itself.
    #[command(subcommand)]
    Firmware(firmware::Command),
    /// Ports that devices opened to the internet through UPnP. Works with most
    /// routers, without Hüter on them.
    #[command(subcommand)]
    Ports(other::Ports),
    /// Read the status of a FRITZ!Box. Changes nothing.
    Fritzbox {
        #[arg(default_value = "192.168.178.1")]
        address: std::net::IpAddr,
        #[arg(long, default_value = "")]
        user: String,
    },
    /// Update the Hüter package on the router.
    UpdateAgent {
        #[arg(long, value_name = "FOLDER")]
        packages: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let say = ask::Ask { yes: cli.yes };

    match cli.command {
        Command::Claim { address, packages, new_password } => {
            set_up(address, &packages, new_password, &say)
        }
        Command::Info => {
            let (_, info) = connect()?;
            if cli.json { print_json(&info) } else { show_info(&info) }
        }
        Command::Check => {
            let findings = connect()?.0.audit()?;
            if cli.json {
                return print_json(&findings);
            }
            for f in &findings {
                println!("{:<10} {:<24} {}", f.risk, f.id, one_line(&f.details));
            }
            println!("{} found. Nothing was changed.", findings.len());
            Ok(())
        }
        Command::Settings => match connect()?.0.bundle()? {
            Some(bundle) => print_json(&bundle),
            None => bail!("Hüter has not set anything up on this router yet"),
        },
        Command::Plan { file } => {
            let bundle = read_bundle(&file)?;
            let changes = plan(&connect()?.0, &bundle)?;
            if cli.json { print_json(&changes) } else { show_changes(&changes) }
        }
        Command::Apply { file, seconds } => {
            let bundle = read_bundle(&file)?;
            use_settings(&connect()?.0, &bundle, seconds, &say)
        }
        Command::Backups => {
            let backups = connect()?.0.backups()?;
            if cli.json {
                return print_json(&backups);
            }
            for b in backups {
                println!("{:>4}  {}  {}", b.id, when(b.at), about(&b));
            }
            Ok(())
        }
        Command::Undo { id } => undo(id, &say),
        Command::Devices => {
            let devices = connect()?.0.devices()?;
            if cli.json {
                return print_json(&devices);
            }
            for d in devices {
                let name = d.name.or(d.host).unwrap_or_else(|| "?".into());
                let state = match (d.paused, d.online) {
                    (true, _) => "paused",
                    (_, true) => "online",
                    _ => "away",
                };
                let new = if d.known { "" } else { "  new" };
                let ip = d.ip.unwrap_or_default();
                println!("{}  {ip:<15} {:<6} {state:<7} {name}{new}", d.mac, d.zone);
            }
            Ok(())
        }
        Command::Device { mac, name, known, pause, resume, bedtime, days } => {
            let bedtime = bedtime.map(|text| parse_bedtime(&text, days)).transpose()?;
            let paused = if pause { Some(true) } else { resume.then_some(false) };
            let change = DeviceChange { mac, name, known, paused, bedtime };
            let before = connect()?.0.set_device(&change)?;
            println!("Done. Before: {}", one_line(&before));
            Ok(())
        }
        Command::AddPhone { name, host, home_only, qr } => {
            add_phone(&name, host, home_only, qr, &say)
        }
        Command::Firmware(command) => firmware::run(command, &say),
        Command::Ports(command) => other::ports(command, cli.json, &say),
        Command::Fritzbox { address, user } => other::fritzbox(address, &user, cli.json, &say),
        Command::UpdateAgent { packages } => {
            let packages = read_packages(&packages)?;
            install(&owner_session()?, &packages)?;
            println!("The Hüter package on the router is up to date.");
            Ok(())
        }
    }
}

fn set_up(address: Address, packages: &PathBuf, change: bool, say: &ask::Ask) -> Result<()> {
    let packages = read_packages(packages)?;
    let mut owner = Owner::default();

    let fresh = Client::new(address, Login::new("root", ""), None)?;
    let router = if fresh.log_in().is_ok() {
        println!("This router has no password yet. Choose one with 12 characters or more.");
        owner.new_password = Some(say.new_password()?);
        fresh
    } else {
        owner.password = say.password("The router's main password")?;
        if change {
            owner.new_password = Some(say.new_password()?);
        }
        let client = fresh.with_login(Login::new("root", &**owner.password))?;
        client.log_in()?;
        client
    };

    let identity = identify(&router)?;
    println!("Found:       {} with OpenWrt {}", identity.model, identity.version);
    if let Some(print) = router.fingerprint() {
        println!("Fingerprint: {print}");
    }
    println!("Hüter will install its package and make a login for this PC.");
    if owner.new_password.is_some() {
        println!("It will also set the main password you chose.");
    }
    say.go_ahead("Set up this router?")?;

    let (pairing, info) =
        claim(address, router.fingerprint(), &owner, &packages, &saved::this_pc())?;
    saved::save(&pairing)?;
    println!("Ready. {} is connected to this PC.", info.board.model);
    Ok(())
}

fn use_settings(agent: &Agent, bundle: &Bundle, seconds: u32, say: &ask::Ask) -> Result<()> {
    show_changes(&plan(agent, bundle)?)?;
    say.go_ahead("Use these settings?")?;
    println!("Saving a backup and changing the settings...");
    let started = agent.apply(bundle, seconds)?;
    keep(agent, &started)?;
    println!("Done, and the router still answers. To go back: hueter-router undo {}", started.id);
    Ok(())
}

fn keep(agent: &Agent, started: &Started) -> Result<()> {
    let old = agent.client().address();
    if let Some(new) = started.address.as_deref().filter(|a| *a != old.ip().to_string()) {
        println!(
            "The router moves to {new}. If this PC loses it, reconnect the cable or Wi-Fi now."
        );
    }
    let now = agent.wait_and_keep(started)?;
    if now != old {
        let mut pairing = saved::load()?;
        pairing.address = now;
        saved::save(&pairing)?;
    }
    Ok(())
}

fn undo(id: Option<u32>, say: &ask::Ask) -> Result<()> {
    let (agent, info) = connect()?;
    if let Some(waiting) = info.pending {
        agent.cancel(waiting.id)?;
        println!("The change that was not kept yet is being taken back.");
        return Ok(());
    }
    let backups = agent.backups()?;
    let backup = match id {
        Some(id) => backups.iter().find(|b| b.id == id),
        None => backups.first(),
    };
    let backup = backup.context("there is no such backup on the router")?;
    println!("Backup {} from {}: {}", backup.id, when(backup.at), about(backup));
    say.go_ahead("Go back to it?")?;
    let started = agent.restore(backup.id, DEFAULT_SECONDS)?;
    keep(&agent, &started)?;
    println!("Done. The settings from before this step are backup {}.", started.id);
    Ok(())
}

fn add_phone(
    name: &str,
    host: Option<String>,
    home_only: bool,
    qr: Option<PathBuf>,
    say: &ask::Ask,
) -> Result<()> {
    let (agent, info) = connect()?;
    let mut bundle = agent.bundle()?.unwrap_or_default();
    let host = match host.or(info.internet.address) {
        Some(host) => host,
        None => bail!("the router has no internet address right now; give one with --host"),
    };
    if bundle.vpn.is_none() {
        // The router makes its own key when the VPN is switched on.
        println!("The home VPN is not on yet. This turns it on first.");
        bundle.vpn =
            Some(Vpn { address: "10.90.0.1/24".to_owned(), port: 51820, peers: Vec::new() });
        use_settings(&agent, &bundle, DEFAULT_SECONDS, say)?;
    }
    let info = agent.info()?;
    let key = info.vpn_public_key.context("the router has no VPN key")?;
    let home = info.lan.context("the router has no home network")?;
    let through = if home_only { Through::HomeOnly } else { Through::Everything };
    let vpn = bundle.vpn.as_mut().context("the VPN is not set up")?;
    let side = RouterSide { public_key: &key, host: &host, home: &home };
    let profile = add_device(vpn, name, &side, through)?;
    use_settings(&agent, &bundle, DEFAULT_SECONDS, say)?;

    if let Some(path) = qr {
        saved::write_private(&path, profile.qr_svg()?.as_bytes())?;
        println!("The QR code is in {}. Delete it after scanning.", path.display());
    }
    println!("\nScan this with the WireGuard app. It is shown only once.\n");
    println!("{}", *profile.qr_text()?);
    println!("{}", *profile.config);
    Ok(())
}

fn connect() -> Result<(Agent, Info)> {
    Ok(saved::load()?.connect()?)
}

/// A session with the main password, for the few things only the owner may do.
fn owner_session() -> Result<Client> {
    let pairing = saved::load()?;
    let password = ask::Ask { yes: false }.password("The router's main password")?;
    let login = Login::new("root", &**password);
    let client = Client::new(pairing.address, login, Some(pairing.fingerprint))?;
    client.log_in()?;
    Ok(client)
}

fn plan(agent: &Agent, bundle: &Bundle) -> Result<Vec<Change>> {
    match agent.plan(bundle) {
        Err(hu_router::agent::AgentError::Refused(problems)) => {
            for p in &problems {
                eprintln!("  {}: {}", if p.at.is_empty() { "file" } else { &p.at }, p.code);
            }
            bail!("the router can't use these settings; nothing was changed")
        }
        other => Ok(other?),
    }
}

fn show_changes(changes: &[Change]) -> Result<()> {
    if changes.is_empty() {
        println!("The router already has these settings.");
    }
    for c in changes {
        let place = match &c.option {
            Some(option) => format!("{}.{}.{option}", c.config, c.section),
            None => format!("{}.{}", c.config, c.section),
        };
        let secret = ["key", "password"].iter().any(|s| place.contains(s));
        let (from, to) = if secret {
            ("(hidden)".to_owned(), "(hidden)".to_owned())
        } else {
            (one_line(&c.from), one_line(&c.to))
        };
        println!("  {:<18} {:<7} {place}: {from} -> {to}", c.topic, c.action);
    }
    Ok(())
}

fn show_info(info: &Info) -> Result<()> {
    let b = &info.board;
    println!("Model:     {} ({})", b.model, b.name);
    println!("OpenWrt:   {} {}, {}", b.version, b.revision, b.target);
    println!("Home:      {}", info.lan.as_deref().unwrap_or("not set up"));
    let internet = if info.internet.up { "connected" } else { "not connected" };
    println!("Internet:  {internet} {}", info.internet.address.as_deref().unwrap_or(""));
    let c = &info.capabilities;
    let can = [
        (c.wifi, "Wi-Fi"),
        (c.wireguard, "home VPN"),
        (c.encrypted_dns, "encrypted DNS"),
        (c.upnp, "UPnP"),
    ];
    let can: Vec<_> = can.iter().filter(|(yes, _)| *yes).map(|(_, name)| *name).collect();
    println!("Can do:    {}", if can.is_empty() { "basics only".into() } else { can.join(", ") });
    if let Some(p) = &info.pending {
        println!("Waiting:   change {} goes back in {} seconds", p.id, p.seconds_left);
    }
    Ok(())
}

fn read_bundle(file: &PathBuf) -> Result<Bundle> {
    let text = std::fs::read_to_string(file)
        .with_context(|| format!("{} can't be read", file.display()))?;
    serde_json::from_str(&text)
        .with_context(|| format!("{} is not a settings file", file.display()))
}

/// The packages come with this tool. The router checks their signature.
fn read_packages(folder: &PathBuf) -> Result<AgentPackages> {
    let find = |name: &str| -> Result<Option<Vec<u8>>> {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            let file = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if file.starts_with(name) && file.ends_with(".apk") {
                return Ok(Some(std::fs::read(path)?));
            }
        }
        Ok(None)
    };
    let context = || format!("{} has no Hüter packages", folder.display());
    Ok(AgentPackages {
        key: std::fs::read_to_string(folder.join("hueter.pem")).with_context(context)?,
        agent: find("hueter-agent-")?.with_context(context)?,
        web_page: find("hueter-webui-")?,
    })
}

fn parse_bedtime(text: &str, days: Vec<String>) -> Result<BedtimeChange> {
    if text == "off" {
        return Ok(BedtimeChange::Remove);
    }
    let (from, to) = text.split_once('-').context("bedtime looks like 21:00-07:00")?;
    Ok(BedtimeChange::Set(Bedtime { from: from.to_owned(), to: to.to_owned(), days }))
}

/// A backup holds the settings from before a change. This is that change.
fn about(backup: &Backup) -> String {
    match backup.topics.as_slice() {
        [] => "before going back".to_owned(),
        topics => format!("before changing {}", topics.join(", ")),
    }
}

fn one_line(value: &Value) -> String {
    match value {
        Value::Null => "nothing".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn when(at: i64) -> String {
    let format = time::macros::format_description!("[year]-[month]-[day] [hour]:[minute] UTC");
    time::OffsetDateTime::from_unix_timestamp(at)
        .ok()
        .and_then(|t| t.format(&format).ok())
        .unwrap_or_else(|| "?".to_owned())
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

type Secret = Zeroizing<String>;

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn no_two_options_clash() {
        // clap only finds this in a debug build, and only for the command in use.
        Cli::command().debug_assert();
    }

    #[test]
    fn a_version_can_be_chosen_for_a_firmware_update() {
        let cli = Cli::parse_from(["hueter-router", "firmware", "update", "--version", "25.12.7"]);
        assert!(matches!(cli.command, Command::Firmware(_)));
    }
}

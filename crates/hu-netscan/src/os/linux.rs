use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use super::{Program, Socket};
use crate::dns::Encryption;
use crate::doors::Share;
use crate::wifi::Nearby;
use crate::{Home, LookError, Mac};

pub(crate) fn neighbours(card: u32) -> Result<Vec<(Ipv4Addr, Mac)>, LookError> {
    let name = netdev::get_interfaces()
        .into_iter()
        .find(|c| c.index == card)
        .ok_or(LookError::NotConnected)?
        .name;
    let table = fs::read_to_string("/proc/net/arp")?;
    Ok(table
        .lines()
        .skip(1)
        .filter_map(|line| {
            // Address, hardware type, flags, hardware address, mask, device
            let parts: Vec<_> = line.split_whitespace().collect();
            let complete =
                u32::from_str_radix(parts.get(2)?.trim_start_matches("0x"), 16).ok()? & 2;
            (complete != 0 && parts.get(5) == Some(&name.as_str()))
                .then(|| Some((parts[0].parse().ok()?, parts[3].parse().ok()?)))?
        })
        .collect())
}

pub(crate) fn sockets() -> Result<Vec<Socket>, LookError> {
    const ESTABLISHED: &str = "01";
    const LISTEN: &str = "0A";
    let owners = socket_owners();
    let mut sockets = Vec::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        // Without IPv6 there is no second file.
        let Ok(table) = fs::read_to_string(file) else { continue };
        for line in table.lines().skip(1) {
            let parts: Vec<_> = line.split_whitespace().collect();
            let [_, local, remote, state, _, _, _, _, _, inode, ..] = parts[..] else { continue };
            let (Some(local), Some(remote)) = (address(local), address(remote)) else { continue };
            let remote = match state {
                ESTABLISHED => Some(remote),
                LISTEN => None,
                _ => continue,
            };
            let process = owners.get(inode).copied().unwrap_or_default();
            sockets.push(Socket { local, remote, process });
        }
    }
    Ok(sockets)
}

/// `0100007F:1F90`: 32-bit words in this machine's byte order.
fn address(text: &str) -> Option<SocketAddr> {
    let (ip, port) = text.split_once(':')?;
    let words: Vec<[u8; 4]> = (0..ip.len() / 8)
        .map(|i| u32::from_str_radix(ip.get(i * 8..i * 8 + 8)?, 16).ok().map(u32::to_ne_bytes))
        .collect::<Option<_>>()?;
    let ip = match words[..] {
        [v4] => IpAddr::from(v4),
        [_, _, _, _] => Ipv6Addr::from(<[u8; 16]>::try_from(words.concat()).ok()?).to_canonical(),
        _ => return None,
    };
    Some((ip, u16::from_str_radix(port, 16).ok()?).into())
}

fn socket_owners() -> HashMap<String, u32> {
    let mut owners = HashMap::new();
    for process in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(id) = process.file_name().to_str().and_then(|n| n.parse().ok()) else { continue };
        // Other people's processes don't show their files.
        for file in fs::read_dir(process.path().join("fd")).into_iter().flatten().flatten() {
            if let Ok(target) = fs::read_link(file.path())
                && let Some(inode) = target.to_str().and_then(|t| t.strip_prefix("socket:["))
            {
                owners.insert(inode.trim_end_matches(']').to_owned(), id);
            }
        }
    }
    owners
}

pub(crate) fn program(process: u32) -> Option<Program> {
    Some(Program { path: fs::read_link(format!("/proc/{process}/exe")).ok()?, name: None })
}

pub(crate) fn dns_encryption(_: &Home) -> Result<Encryption, LookError> {
    Err(LookError::Unsupported)
}

pub(crate) fn shares() -> Result<Vec<Share>, LookError> {
    Err(LookError::Unsupported)
}

pub(crate) fn nearby_wifi() -> Result<Nearby, LookError> {
    Err(LookError::Unsupported)
}

pub(crate) fn online() -> Result<bool, LookError> {
    Err(LookError::Unsupported)
}

//! Which apps are talking to which places right now.

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::{Country, LookError, country, os, plain};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct App {
    /// "Firefox", or the file's name if it has no better one.
    pub name: String,
    /// Nothing for Windows itself, and for programs of other people.
    pub path: Option<String>,
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Connection {
    pub address: IpAddr,
    pub port: u16,
    /// How many connections go there at the same time.
    pub count: u32,
    /// Inside the home network, not on the internet.
    pub at_home: bool,
    /// Where the address is registered.
    pub country: Option<Country>,
}

pub fn look() -> Result<Vec<App>, LookError> {
    let sockets = os::sockets()?;
    let mut programs = HashMap::new();
    Ok(group(sockets.into_iter().filter_map(|socket| {
        let remote = socket.remote?;
        let (name, path) =
            programs.entry(socket.process).or_insert_with(|| describe(socket.process)).clone();
        Some((name, path, remote.ip().to_canonical(), remote.port()))
    })))
}

/// A name for the person, and where the file is.
pub(crate) fn describe(process: u32) -> (String, Option<String>) {
    let Some(program) = os::program(process) else {
        return ("Windows or another person's app".to_owned(), None);
    };
    let file = program.path.file_stem().and_then(|name| plain(&name.to_string_lossy()));
    let name = program.name.or(file).unwrap_or_else(|| "An app without a name".to_owned());
    (name, Some(program.path.to_string_lossy().into_owned()))
}

fn group(connections: impl Iterator<Item = (String, Option<String>, IpAddr, u16)>) -> Vec<App> {
    type Places = BTreeMap<(IpAddr, u16), u32>;
    let mut apps: BTreeMap<(Option<String>, String), Places> = BTreeMap::new();
    for (name, path, address, port) in connections {
        // Programs talking to themselves aren't using the network.
        if !address.is_loopback() {
            *apps.entry((path, name)).or_default().entry((address, port)).or_default() += 1;
        }
    }
    let mut apps: Vec<App> = apps
        .into_iter()
        .map(|((path, name), places)| {
            let mut connections: Vec<_> = places
                .into_iter()
                .map(|((address, port), count)| Connection {
                    address,
                    port,
                    count,
                    at_home: at_home(address),
                    country: country::country(address),
                })
                .collect();
            connections.sort_by_key(|c| c.at_home);
            App { name, path, connections }
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

pub(crate) fn at_home(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_loopback(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_app_and_place() {
        let one = |name: &str, ip: &str| {
            (name.to_owned(), Some(format!("/{name}")), ip.parse().unwrap(), 443)
        };
        let apps = group(
            [
                one("mail", "192.168.1.5"),
                one("mail", "8.8.8.8"),
                one("mail", "8.8.8.8"),
                one("Browser", "8.8.8.8"),
                one("quiet", "127.0.0.1"),
            ]
            .into_iter(),
        );
        assert_eq!(apps.iter().map(|a| &a.name).collect::<Vec<_>>(), ["Browser", "mail"]);
        let mail = &apps[1].connections;
        assert_eq!((mail[0].count, mail[0].at_home), (2, false));
        assert_eq!(mail[0].country, Country::new("US"));
        assert!(mail[1].at_home && mail[1].country.is_none());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn finds_this_test_among_the_listeners() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = os::sockets()
            .unwrap()
            .into_iter()
            .find(|s| s.local == door.local_addr().unwrap() && s.remote.is_none())
            .unwrap();
        assert_eq!(socket.process, std::process::id());
        let (_, path) = describe(socket.process);
        assert_eq!(path.unwrap(), std::env::current_exe().unwrap().to_string_lossy());

        let caller = std::net::TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let sockets = os::sockets().unwrap();
        let own = sockets.iter().find(|s| s.local == caller.local_addr().unwrap()).unwrap();
        assert_eq!(own.remote, Some(door.local_addr().unwrap()));
    }
}

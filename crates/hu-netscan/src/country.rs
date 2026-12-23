//! Which country an internet address is registered in.
//!
//! `data/countries.gz` is made from the IPFire Location database by
//! `examples/make_data.rs`. See `data/README.md`. It says where the owner of an
//! address registered it. That is often, but not always, where the computer is.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};

/// Two letters, such as `DE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, export_to = "network/", as = "String")
)]
pub struct Country([u8; 2]);

impl Country {
    pub fn new(code: &str) -> Option<Self> {
        let code: [u8; 2] = code.as_bytes().try_into().ok()?;
        code.iter().all(u8::is_ascii_uppercase).then_some(Self(code))
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("??")
    }
}

impl TryFrom<String> for Country {
    type Error = &'static str;

    fn try_from(code: String) -> Result<Self, Self::Error> {
        Self::new(&code).ok_or("a country is two capital letters")
    }
}

impl From<Country> for String {
    fn from(country: Country) -> Self {
        country.as_str().to_owned()
    }
}

/// Where each block starts, and whose it is. A block ends where the next one
/// starts; the space between known blocks is a block of nobody.
#[derive(Default)]
struct Table {
    starts: Vec<u64>,
    owners: Vec<Option<Country>>,
}

#[derive(Default)]
struct Countries {
    v4: Table,
    /// The first 64 bits. Nobody registers anything smaller.
    v6: Table,
}

static COUNTRIES: LazyLock<Countries> = LazyLock::new(|| {
    let mut bytes = Vec::new();
    let file = &include_bytes!("../data/countries.gz")[..];
    // The file is part of the program, and a test reads all of it.
    GzDecoder::new(file)
        .read_to_end(&mut bytes)
        .ok()
        .and_then(|_| {
            let mut rest = &bytes[..];
            Some(Countries { v4: Table::read(&mut rest)?, v6: Table::read(&mut rest)? })
        })
        .unwrap_or_default()
});

impl Table {
    /// A count, then for each block the distance from the last start (LEB128)
    /// and two letters, `??` for nobody. The list itself says `ZZ` for nobody too.
    fn read(bytes: &mut &[u8]) -> Option<Self> {
        let count = usize::try_from(number(bytes)?).ok()?;
        let mut table = Self::default();
        let mut start = 0_u64;
        for _ in 0..count {
            start = start.checked_add(number(bytes)?)?;
            let (code, rest) = bytes.split_at_checked(2)?;
            *bytes = rest;
            table.starts.push(start);
            let owner = Country::new(std::str::from_utf8(code).ok()?);
            table.owners.push(owner.filter(|owner| owner.as_str() != "ZZ"));
        }
        Some(table)
    }

    fn owner(&self, address: u64) -> Option<Country> {
        let after = self.starts.partition_point(|&start| start <= address);
        self.owners[after.checked_sub(1)?]
    }

    fn blocks(&self, country: Country, last: u64) -> impl Iterator<Item = (u64, u64)> {
        self.owners.iter().enumerate().filter(move |(_, owner)| **owner == Some(country)).map(
            move |(i, _)| (self.starts[i], self.starts.get(i + 1).map_or(last, |next| next - 1)),
        )
    }
}

fn number(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0_u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Nothing for private and unregistered addresses.
pub fn country(address: IpAddr) -> Option<Country> {
    match address.to_canonical() {
        IpAddr::V4(ip) => COUNTRIES.v4.owner(u32::from(ip).into()),
        IpAddr::V6(ip) => COUNTRIES.v6.owner((u128::from(ip) >> 64) as u64),
    }
}

/// Every address block of a country, first and last address, for a firewall
/// rule.
pub fn blocks(country: Country) -> Vec<(IpAddr, IpAddr)> {
    let v4 = COUNTRIES.v4.blocks(country, u32::MAX.into()).map(|(first, last)| {
        (Ipv4Addr::from(first as u32).into(), Ipv4Addr::from(last as u32).into())
    });
    let v6 = COUNTRIES.v6.blocks(country, u64::MAX).map(|(first, last)| {
        let last = u128::from(last) << 64 | u128::from(u64::MAX);
        (Ipv6Addr::from(u128::from(first) << 64).into(), Ipv6Addr::from(last).into())
    });
    v4.chain(v6).collect()
}

/// Every country in the list, in alphabetical order.
pub fn all() -> Vec<Country> {
    let mut all: Vec<_> = COUNTRIES.v4.owners.iter().copied().flatten().collect();
    all.sort_unstable();
    all.dedup();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(ip: &str) -> Option<String> {
        country(ip.parse().unwrap()).map(String::from)
    }

    #[test]
    fn knows_where_well_known_addresses_are_registered() {
        assert_eq!(of("8.8.8.8").as_deref(), Some("US"));
        assert_eq!(of("193.0.6.139").as_deref(), Some("NL"));
        assert_eq!(of("2001:200::1").as_deref(), Some("JP"));
        assert_eq!(of("::ffff:8.8.8.8").as_deref(), Some("US"));
        for private in ["192.168.1.1", "10.0.0.1", "127.0.0.1", "fe80::1", "fd00::1"] {
            assert_eq!(of(private), None, "{private}");
        }
    }

    #[test]
    fn blocks_hold_exactly_the_addresses_of_the_country() {
        let nl = Country::new("NL").unwrap();
        let blocks = blocks(nl);
        assert!(blocks.len() > 100);
        for (first, last) in blocks {
            assert!(first <= last);
            assert_eq!((country(first), country(last)), (Some(nl), Some(nl)));
        }
        assert!(all().len() > 200, "{}", all().len());
    }

    #[test]
    fn only_capital_letters_are_a_country() {
        for bad in ["", "D", "de", "DEU", "??", "É"] {
            assert_eq!(Country::new(bad), None, "{bad}");
        }
    }
}

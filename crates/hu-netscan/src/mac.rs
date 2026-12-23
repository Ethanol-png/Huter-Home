use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A network card's address. Written as `a4:83:e7:01:02:03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, export_to = "network/", as = "String")
)]
pub struct Mac(pub [u8; 6]);

impl Mac {
    /// Phones and laptops make up a new address for each network to avoid
    /// being followed. Such an address says nothing about the maker, and may
    /// change.
    pub const fn is_made_up(self) -> bool {
        self.0[0] & 0b10 != 0
    }

    /// Whether this can belong to one device, unlike broadcast, multicast and
    /// the empty address.
    pub fn is_device(self) -> bool {
        self.0[0] & 1 == 0 && self.0 != [0; 6]
    }
}

impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{g:02x}")
    }
}

#[derive(Debug, thiserror::Error)]
#[error("this isn't a network card address")]
pub struct NotAMac;

impl FromStr for Mac {
    type Err = NotAMac;

    fn from_str(text: &str) -> Result<Self, NotAMac> {
        let mut parts = text.trim().split([':', '-']);
        let mut mac = [0; 6];
        for byte in &mut mac {
            let part = parts.next().filter(|p| (1..=2).contains(&p.len())).ok_or(NotAMac)?;
            *byte = u8::from_str_radix(part, 16).map_err(|_| NotAMac)?;
        }
        if parts.next().is_some() { Err(NotAMac) } else { Ok(Self(mac)) }
    }
}

impl TryFrom<String> for Mac {
    type Error = NotAMac;

    fn try_from(text: String) -> Result<Self, NotAMac> {
        text.parse()
    }
}

impl From<Mac> for String {
    fn from(mac: Mac) -> Self {
        mac.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_common_spellings() {
        let mac: Mac = "A4-83-E7-01-02-03".parse().unwrap();
        assert_eq!(mac.to_string(), "a4:83:e7:01:02:03");
        assert_eq!("a4:83:e7:1:2:3".parse::<Mac>().unwrap(), mac);
        for bad in
            ["", "a4:83:e7:01:02", "a4:83:e7:01:02:03:04", "a4:83:e7:01:02:zz", "+1:0:0:0:0:0x"]
        {
            assert!(bad.parse::<Mac>().is_err(), "{bad}");
        }
    }

    #[test]
    fn knows_made_up_and_group_addresses() {
        assert!(Mac([0xda, 1, 2, 3, 4, 5]).is_made_up());
        assert!(!Mac([0xa4, 0x83, 0xe7, 1, 2, 3]).is_made_up());
        assert!(!Mac([0xff; 6]).is_device());
        assert!(!Mac([0x01, 0, 0x5e, 0, 0, 1]).is_device());
        assert!(!Mac([0; 6]).is_device());
    }
}

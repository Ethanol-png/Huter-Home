use std::net::{IpAddr, Ipv4Addr};

use netdev::Interface;
use netdev::interface::types::InterfaceType;
use serde::{Deserialize, Serialize};

use crate::{LookError, Mac};

/// The network this PC is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export, export_to = "network/"))]
pub struct Home {
    /// Windows' number and id for the network card.
    pub card: u32,
    pub card_id: String,
    pub address: Ipv4Addr,
    pub prefix: u8,
    pub mac: Option<Mac>,
    pub router: Option<Ipv4Addr>,
    pub router_mac: Option<Mac>,
    pub dns: Vec<IpAddr>,
    pub wifi: bool,
    /// Has an IPv6 address that the whole internet could reach, if the router
    /// lets it.
    pub public_v6: bool,
    /// Bits per second between this PC and the router or access point.
    #[cfg_attr(feature = "bindings", ts(type = "number | null"))]
    pub link_speed: Option<u64>,
}

impl Home {
    pub fn look() -> Result<Self, LookError> {
        let cards = netdev::get_interfaces();
        // With a VPN on, the default way out isn't the home network.
        let usable = |card: &&Interface| {
            card.is_up() && !card.is_loopback() && !card.is_tun() && !card.ipv4.is_empty()
        };
        let leads_out =
            |card: &&Interface| card.gateway.as_ref().is_some_and(|router| !router.ipv4.is_empty());
        let card = cards
            .iter()
            .filter(usable)
            .find(|card| card.default && leads_out(card))
            .or_else(|| cards.iter().filter(usable).find(leads_out))
            .or_else(|| cards.iter().filter(usable).find(|card| card.is_physical()))
            .ok_or(LookError::NotConnected)?;
        let net = card.ipv4.first().ok_or(LookError::NotConnected)?;
        let mac = |m: netdev::MacAddr| Some(Mac(m.octets())).filter(|m| m.is_device());
        Ok(Self {
            card: card.index,
            card_id: card.name.clone(),
            address: net.addr(),
            prefix: net.prefix_len(),
            mac: card.mac_addr.and_then(mac),
            router: card.gateway.as_ref().and_then(|r| r.ipv4.first().copied()),
            router_mac: card.gateway.as_ref().and_then(|r| mac(r.mac_addr)),
            dns: card.dns_servers.clone(),
            wifi: card.if_type == InterfaceType::Wireless80211,
            public_v6: card.has_global_ipv6(),
            link_speed: card.receive_speed.or(card.transmit_speed).filter(|&speed| speed > 0),
        })
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        let mask = mask(self.prefix);
        u32::from(ip) & mask == u32::from(self.address) & mask
    }

    /// Every address another device could have. A large network is cut down to
    /// the 1022 addresses around this PC.
    pub fn others(&self) -> impl Iterator<Item = Ipv4Addr> {
        let own = u32::from(self.address);
        let mask = mask(self.prefix.clamp(22, 32));
        let (first, last) = (own & mask, own | !mask);
        // Networks of one or two addresses have no broadcast address.
        let edge = u32::from(self.prefix < 31);
        (first + edge..=last - edge).filter(move |&ip| ip != own).map(Ipv4Addr::from)
    }
}

const fn mask(prefix: u8) -> u32 {
    if prefix == 0 { 0 } else { u32::MAX << (32 - prefix as u32) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn home(address: [u8; 4], prefix: u8) -> Home {
        Home {
            card: 1,
            card_id: "test".to_owned(),
            address: address.into(),
            prefix,
            mac: None,
            router: None,
            router_mac: None,
            dns: Vec::new(),
            wifi: false,
            public_v6: false,
            link_speed: None,
        }
    }

    #[test]
    fn covers_the_network_without_its_edges_or_this_pc() {
        let all: Vec<_> = home([192, 168, 1, 7], 24).others().collect();
        assert_eq!(all.len(), 253);
        assert_eq!((all[0], all[252]), ([192, 168, 1, 1].into(), [192, 168, 1, 254].into()));
        assert!(!all.contains(&[192, 168, 1, 7].into()));
        assert_eq!(home([10, 0, 5, 1], 8).others().count(), 1021);
        assert_eq!(
            home([10, 0, 0, 0], 31).others().collect::<Vec<_>>(),
            [Ipv4Addr::from([10, 0, 0, 1])]
        );
        assert_eq!(home([255, 255, 255, 255], 32).others().count(), 0);
    }

    #[test]
    fn knows_which_addresses_are_at_home() {
        let home = home([192, 168, 1, 7], 24);
        assert!(home.contains([192, 168, 1, 250].into()));
        assert!(!home.contains([192, 168, 2, 1].into()));
    }
}

//! The home VPN: reach home from outside, without opening anything else.
//!
//! Uses WireGuard, with an extra shared secret per device. That secret also
//! protects recorded traffic if somebody breaks today's key exchange with a
//! quantum computer later.

use std::net::Ipv4Addr;

use hu_crypto::CryptoError;
pub use hu_crypto::wireguard::is_key;
use hu_crypto::wireguard::{KeyPair, preshared_key};
use zeroize::Zeroizing;

use crate::bundle::{Peer, Vpn};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VpnError {
    #[error("there is no free address left for another device")]
    Full,
    #[error("{0:?} is not an address and port")]
    BadEndpoint(String),
    #[error("the router has no VPN key yet")]
    NoRouterKey,
    #[error("the QR code can't be drawn")]
    Qr,
    #[error(transparent)]
    Crypto(#[from] CryptoError),
}

/// What the device sends through the tunnel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// Only traffic for the home network.
    HomeOnly,
    /// Everything, so public Wi-Fi sees nothing.
    Everything,
}

/// The settings for one phone or laptop. They contain its private key, so they
/// are shown once and not stored.
pub struct DeviceProfile {
    pub config: Zeroizing<String>,
}

impl DeviceProfile {
    /// A QR code for the WireGuard app, as an SVG picture.
    pub fn qr_svg(&self) -> Result<Zeroizing<String>, VpnError> {
        let code = qrcode::QrCode::new(self.config.as_bytes()).map_err(|_| VpnError::Qr)?;
        Ok(Zeroizing::new(
            code.render::<qrcode::render::svg::Color<'_>>().min_dimensions(240, 240).build(),
        ))
    }

    /// The same QR code for a terminal.
    pub fn qr_text(&self) -> Result<Zeroizing<String>, VpnError> {
        let code = qrcode::QrCode::new(self.config.as_bytes()).map_err(|_| VpnError::Qr)?;
        Ok(Zeroizing::new(code.render::<qrcode::render::unicode::Dense1x2>().build()))
    }
}

/// Everything about the router that a device needs to know.
#[derive(Debug, Clone)]
pub struct RouterSide<'a> {
    pub public_key: &'a str,
    /// Public address or name, such as `home.example.org` or `203.0.113.7`.
    pub host: &'a str,
    /// The home network, such as `192.168.1.0/24`.
    pub home: &'a str,
}

/// Adds a device to the VPN and returns the settings to put on it.
///
/// Its private key is made here and goes to the device only. The router gets
/// the public half.
pub fn add_device(
    vpn: &mut Vpn,
    name: &str,
    router: &RouterSide<'_>,
    through: Through,
) -> Result<DeviceProfile, VpnError> {
    if !is_key(router.public_key) {
        return Err(VpnError::NoRouterKey);
    }
    let host_ok = !router.host.is_empty()
        && router.host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b));
    if !host_ok {
        return Err(VpnError::BadEndpoint(router.host.to_owned()));
    }

    let address = free_address(vpn).ok_or(VpnError::Full)?;
    let router_ip = vpn.address.split('/').next().unwrap_or_default().to_owned();
    let keys = KeyPair::random()?;
    let preshared = preshared_key()?;

    vpn.peers.push(Peer {
        name: name.to_owned(),
        public_key: keys.public,
        preshared_key: preshared.to_string(),
        address,
    });

    let allowed = match through {
        Through::HomeOnly => format!("{}, {router_ip}/32", router.home),
        Through::Everything => "0.0.0.0/0, ::/0".to_owned(),
    };
    Ok(DeviceProfile {
        config: Zeroizing::new(format!(
            "[Interface]\nPrivateKey = {}\nAddress = {address}/32\nDNS = {router_ip}\n\n\
             [Peer]\nPublicKey = {}\nPresharedKey = {}\nAllowedIPs = {allowed}\n\
             Endpoint = {}:{}\nPersistentKeepalive = 25\n",
            *keys.private, router.public_key, *preshared, router.host, vpn.port,
        )),
    })
}

fn free_address(vpn: &Vpn) -> Option<Ipv4Addr> {
    let (ip, bits) = vpn.address.split_once('/')?;
    let router = u32::from(ip.parse::<Ipv4Addr>().ok()?);
    let bits: u32 = bits.parse().ok().filter(|b| (16..=30).contains(b))?;
    let first = router & (u32::MAX << (32 - bits));
    let last = first | (u32::MAX >> bits);
    (first + 1..last)
        .filter(|a| *a != router)
        .map(Ipv4Addr::from)
        .find(|a| vpn.peers.iter().all(|p| p.address != *a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vpn() -> Vpn {
        Vpn { address: "10.9.0.1/29".into(), port: 51820, peers: vec![] }
    }

    fn router(key: &str) -> RouterSide<'_> {
        RouterSide { public_key: key, host: "203.0.113.7", home: "192.168.1.0/24" }
    }

    #[test]
    fn a_device_gets_its_own_key_secret_and_address() {
        let key = preshared_key().unwrap();
        let mut vpn = vpn();
        let phone = add_device(&mut vpn, "Phone", &router(&key), Through::Everything).unwrap();
        let laptop = add_device(&mut vpn, "Laptop", &router(&key), Through::HomeOnly).unwrap();

        assert_eq!(vpn.peers[0].address, Ipv4Addr::new(10, 9, 0, 2));
        assert_eq!(vpn.peers[1].address, Ipv4Addr::new(10, 9, 0, 3));
        assert_ne!(vpn.peers[0].preshared_key, vpn.peers[1].preshared_key);

        // The private key never ends up in the bundle that goes to the router.
        let line = phone.config.lines().find_map(|l| l.strip_prefix("PrivateKey = ")).unwrap();
        assert!(is_key(line));
        assert!(!serde_json::to_string(&vpn).unwrap().contains(line));
        assert!(laptop.config.contains("AllowedIPs = 192.168.1.0/24, 10.9.0.1/32"));
        assert!(phone.qr_svg().unwrap().contains("<svg"));
    }

    #[test]
    fn stops_when_the_network_is_full() {
        let key = preshared_key().unwrap();
        let mut vpn = vpn();
        for i in 0..5 {
            add_device(&mut vpn, &format!("d{i}"), &router(&key), Through::HomeOnly).unwrap();
        }
        let sixth = add_device(&mut vpn, "one too many", &router(&key), Through::HomeOnly);
        assert_eq!(sixth.err(), Some(VpnError::Full));
        assert_eq!(vpn.peers.len(), 5);
    }

    #[test]
    fn an_address_can_not_smuggle_in_extra_settings() {
        let key = preshared_key().unwrap();
        let side = RouterSide { host: "a\nPostUp = evil", ..router(&key) };
        let result = add_device(&mut vpn(), "x", &side, Through::HomeOnly);
        assert!(matches!(result.err(), Some(VpnError::BadEndpoint(_))));
    }
}

//! Talks to the router at home.
//!
//! Hüter Router is standard OpenWrt with a small Hüter package on top. This
//! crate is the PC side of it:
//!
//! - [`firmware`] finds and checks OpenWrt images, [`flash`] installs them.
//! - [`claim`] sets up a fresh router and pairs it with this PC.
//! - [`agent`] reads and changes settings, always with a way back.
//! - [`other`] is for routers that don't run Hüter.
//! - [`bundle`] is the settings document, [`wishes`] is the part of it that has
//!   a form in the app, [`vpn`] adds phones to the home VPN.

pub mod agent;
pub mod bundle;
pub mod claim;
pub mod client;
pub mod device;
pub mod firmware;
pub mod flash;
pub mod other;
mod tls;
pub mod vpn;
pub mod wishes;

pub use tls::Fingerprint;

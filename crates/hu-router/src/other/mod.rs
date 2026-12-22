//! Routers that don't run Hüter.
//!
//! Most home routers offer a small standard interface to the network. It is
//! enough to list the ports that devices have opened to the internet and close
//! the ones the person picks ([`upnp`]). FRITZ!Box routers also tell more about
//! themselves to somebody who knows the password ([`fritzbox`]).
//!
//! Everything a router or another device says here is data from outside. Only
//! answers from inside the home are used, and only the device that answered is
//! ever contacted.

pub mod fritzbox;
mod soap;
pub mod upnp;

pub use soap::SoapError;

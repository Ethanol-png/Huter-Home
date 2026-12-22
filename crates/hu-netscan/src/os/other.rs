use std::net::Ipv4Addr;

use super::{Program, Socket};
use crate::dns::Encryption;
use crate::doors::Share;
use crate::wifi::Nearby;
use crate::{Home, LookError, Mac};

pub(crate) fn neighbours(_: u32) -> Result<Vec<(Ipv4Addr, Mac)>, LookError> {
    Err(LookError::Unsupported)
}

pub(crate) fn sockets() -> Result<Vec<Socket>, LookError> {
    Err(LookError::Unsupported)
}

pub(crate) fn program(_: u32) -> Option<Program> {
    None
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

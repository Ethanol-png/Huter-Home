//! What only the operating system knows. Hüter is made for Windows. The Linux
//! part is there so that the same code can be tried on a small test network;
//! other systems say that they don't have it.

use std::net::SocketAddr;
use std::path::PathBuf;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(not(any(windows, target_os = "linux")))]
#[path = "other.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

pub(crate) use system::*;

/// One end of a connection, or a program waiting for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Socket {
    pub local: SocketAddr,
    /// Nothing for a program that waits for connections.
    pub remote: Option<SocketAddr>,
    pub process: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    pub path: PathBuf,
    /// The name its maker gave it, if the file has one.
    pub name: Option<String>,
}

//! The named pipe itself.
#![allow(unsafe_code)]

use std::fs::OpenOptions;
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{AsRawHandle as _, IntoRawHandle as _};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use hu_fix::Problem;
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
use tokio::sync::Semaphore;
use windows::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, SECURITY_IDENTIFICATION};

use super::identity;
use super::security::{Security, pipe_is_trusted};
use crate::server::{Service, serve};

pub const PIPE: &str = r"\\.\pipe\hueterd";

/// Reading, writing, and looking at the owner. It leaves out the right to make
/// another pipe with the same name.
const TALK: u32 = 0x0012_019b;

/// The administrators own it. The system and administrators may do everything,
/// and whoever is signed in may talk. Nobody else is on the list, so other
/// PCs, services and guests can't open it.
const ACCESS: &str = "O:BAG:SYD:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;IU)";

/// More than this wait in line.
const MAX_CONNECTIONS: usize = 32;

/// Answers requests until `stop` is done.
pub async fn listen(service: Arc<Service>, stop: impl Future<Output = ()>) -> io::Result<()> {
    let security = Security::parse(ACCESS)?;
    let places = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut stop = pin!(stop);
    // If another program made a pipe with this name first, this fails.
    let mut next = create(&security, true)?;
    loop {
        let place = tokio::select! {
            () = &mut stop => return Ok(()),
            place = Arc::clone(&places).acquire_owned() => place.map_err(io::Error::other)?,
        };
        let connected = tokio::select! {
            () = &mut stop => return Ok(()),
            connected = next.connect() => connected,
        };
        // The next pipe has to exist before this one is given away, or a program
        // could take the name in between.
        let pipe = std::mem::replace(&mut next, create(&security, false)?);
        if connected.is_err() {
            // It hung up while connecting.
            continue;
        }
        let service = Arc::clone(&service);
        tokio::spawn(async move {
            let identify = |pipe: &NamedPipeServer| {
                identity::of_pipe(HANDLE(pipe.as_raw_handle())).map_err(Problem::failed)
            };
            // A broken connection only matters to the one who broke it.
            let _ = serve(&service, pipe, identify).await;
            drop(place);
        });
    }
}

fn create(security: &Security, first: bool) -> io::Result<NamedPipeServer> {
    let mut attributes = security.attributes();
    let mut options = ServerOptions::new();
    // One more than the places, for the one that waits.
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true)
        .max_instances(MAX_CONNECTIONS + 2);
    // SAFETY: the pointer is to a valid SECURITY_ATTRIBUTES, and what that points
    // to lives as long as `security`.
    unsafe { options.create_with_security_attributes_raw(PIPE, (&raw mut attributes).cast()) }
}

/// Connects to the service, and makes sure that it is the service.
pub async fn connect() -> Result<NamedPipeClient, Problem> {
    let mut tries = 0;
    let file = loop {
        let opened = OpenOptions::new()
            .access_mode(TALK)
            // The service may see who we are, but not act as us.
            .security_qos_flags(SECURITY_IDENTIFICATION.0)
            .custom_flags(FILE_FLAG_OVERLAPPED.0)
            .open(PIPE);
        match opened {
            Ok(file) => break file,
            Err(error) if is_busy(&error) && tries < 50 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(_) => return Err(Problem::NoService),
        }
    };
    if !pipe_is_trusted(HANDLE(file.as_raw_handle())).map_err(Problem::failed)? {
        return Err(Problem::NoService);
    }
    // SAFETY: it is a pipe opened for overlapped use, and the file gives up its
    // handle.
    unsafe { NamedPipeClient::from_raw_handle(file.into_raw_handle()) }.map_err(Problem::failed)
}

fn is_busy(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
}

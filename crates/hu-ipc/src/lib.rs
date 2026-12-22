//! The line between the app and the `hueterd` service.
//!
//! The app runs without administrator rights; the service has them. Any program
//! on the PC can try to talk to the service, so everything it receives is
//! treated as hostile:
//!
//! - One connection carries one [`Request`]. The list is short and fixed, and
//!   none of them runs a command.
//! - Messages have a size limit and a time limit, and anything unexpected in one
//!   is an error.
//! - [`caller`] decides who may ask for what. A change that makes the PC less
//!   safe has to be approved by an administrator in Windows' own prompt.
//!
//! [`serve`] and [`ask`] are the two ends. They work on any stream, so the rules
//! are tested without Windows.

pub mod caller;
mod client;
mod frame;
mod message;
mod server;
#[cfg(windows)]
mod windows;

pub use client::{Client, ask};
pub use frame::{FrameError, MAX_REPLY, MAX_REQUEST};
pub use message::{Reply, Request, Status, Ticket, VERSION};
pub use server::{Service, serve};
#[cfg(windows)]
pub use windows::{PIPE, listen, security};

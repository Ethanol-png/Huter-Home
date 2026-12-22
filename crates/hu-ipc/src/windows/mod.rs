//! The Windows side: the pipe, who is on the other end of it, and the prompt.
//!
//! The rest of the crate has no `unsafe`. Here Windows' own functions need it.

mod elevate;
mod identity;
mod pipe;
pub mod security;

pub(crate) use elevate::ask_administrator;
pub(crate) use pipe::connect;
pub use pipe::{PIPE, listen};

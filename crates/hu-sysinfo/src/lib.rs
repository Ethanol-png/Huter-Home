//! What Windows knows about this PC.
//!
//! [`probe`] is the only way in, and it has no way to change anything: checks
//! built on it can't write even by mistake. The one exception in this crate is
//! [`startup::change`], which switches the user's own startup items on and off
//! and returns what to put back.

pub mod about;
pub mod battery;
pub mod crashes;
pub mod devices;
pub mod drives;
pub mod list_file;
pub mod probe;
pub mod quiet;
pub mod speed;
pub mod startup;

pub use probe::{Hive, Probe, ReadError, Row, Value};

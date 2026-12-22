//! Changes Hüter can make to a PC, and the way back from each.
//!
//! A change is an [`Action`]: a name, typed parameters, and three functions that
//! read the state, change it, and put it back. The [`Engine`] runs actions, and
//! is the only thing that does. It reads the old state, writes it to the
//! [`Journal`], makes the change, reads the state again to see that it really
//! changed, and only then says that it worked.
//!
//! Something that only reads, but needs administrator rights to do so, is a
//! [`Look`].
//!
//! The same engine runs inside the app, for the signed-in user's own settings,
//! and inside the `hueterd` service, for settings of the whole PC. Neither can
//! run anything that isn't in its [`Actions`] list.

mod action;
mod actions;
mod engine;
mod journal;
mod problem;

pub use action::{About, Action, Approval, Look, Reach, Tell};
pub use actions::Actions;
pub use engine::{Applied, Engine};
pub use journal::{Entry, Journal, Stage};
pub use problem::Problem;

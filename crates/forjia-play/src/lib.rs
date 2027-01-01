//! Opens a game in its own window for a person, pauses it, plays it tick by tick and closes it, and
//! proves that what the person played can be repeated.
//!
//! ForjIA says how a game is opened and the game itself keeps the play, so this crate knows neither
//! the files of a game nor the format of a play.

mod session;
mod wire;

pub use session::{Closing, Order, Session};
pub use wire::{End, Event, Failure, Place, Pointed, Proof, Thing};

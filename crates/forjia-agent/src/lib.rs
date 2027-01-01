//! Talks with an agent that the person has installed, over the Agent Client Protocol (ACP).
//!
//! The agent is another program with its own account and models; the editor only sends what the
//! person writes and shows what comes back. This crate knows nothing about windows.

mod conversation;
mod installed;
mod session;
mod text;
mod wire;

pub use conversation::{Conversation, Entry, Pending, State, Step};
pub use installed::{Installed, find_installed, known_names, orders_in};
pub use session::{Closing, Session};
pub use text::{clean, one_line, short};
pub use wire::{Answer, AnswerKind, Event, Question, StepChange, StepState, TurnEnd};

#[cfg(feature = "pretend")]
pub use session::Order;

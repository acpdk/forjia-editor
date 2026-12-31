//! The board of the editor without its window: where things are, what the person drew and the
//! file that keeps both.
//!
//! Nothing here draws or knows about the screen, so every rule of the board has a plain test.

mod camera;
mod file;
mod hand;
mod layout;

pub use camera::Camera;
pub use file::{Board, BoardError, BoardFile, Edit, MAX_POINTS, MAX_STROKES, Stroke};
pub use hand::{hand_drawn_box, hand_drawn_line, seed_of};
pub use layout::{Card, CardKind, Heading, Layout};

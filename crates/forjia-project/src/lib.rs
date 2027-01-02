//! What ForjIA writes in the folder of a game, read for the editor.
//!
//! The files of the game are the truth. This crate only reads them, keeps no copy on disk and
//! knows nothing about windows, so an agent can change the same game at the same time.

mod flow;
mod game;
mod plan;
mod program;
mod reader;
mod runs;
mod text;

pub use flow::{
    Flow, FlowError, LevelState, Stage, StageState, Verdict, answer_of, forjia_command,
    hide_console, read_flow,
};
pub use game::{Game, Level};
pub use plan::{Plan, Status, Task};
pub use program::{find_program, program_folders};
pub use reader::{OpenError, Reader, Snapshot};
pub use runs::BotRun;
pub use text::{MAX_FILE_BYTES, read_bounded};

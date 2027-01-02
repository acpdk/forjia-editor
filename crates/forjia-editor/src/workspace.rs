//! One open game: what is known about it, and what the person is doing on its board.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui::{Context, Pos2, TextureHandle, TextureOptions};
use forjia_agent::Installed;
use forjia_board::{Board, BoardFile, Camera, Edit, Layout, Stroke};
use forjia_project::{Flow, FlowError, Snapshot, Task, Verdict};

use crate::agent::{Chat, Doubt};
use crate::play::Game;
use crate::pointed::Pointed;
use crate::texts::Texts;
use crate::watch::{News, Watch};

/// Changes to the board that can be undone.
const MAX_UNDO: usize = 200;

/// What dragging on the board does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Chooses cards and moves them.
    #[default]
    Select,
    /// Moves the board.
    Hand,
    /// Draws.
    Pencil,
}

/// Which page of the right panel is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// What the agents do.
    #[default]
    Team,
    /// What is chosen.
    Element,
    /// The conversation with an agent.
    Agent,
}

/// A program that the window started and that is ending.
pub enum Closing {
    Agent(forjia_agent::Closing),
    Game(forjia_play::Closing),
}

impl Closing {
    /// Whether the program is gone.
    pub fn is_over(&self) -> bool {
        match self {
            Self::Agent(agent) => agent.is_over(),
            Self::Game(game) => game.is_over(),
        }
    }

    /// Waits until the program is gone.
    pub fn wait(self) {
        match self {
            Self::Agent(agent) => agent.wait(),
            Self::Game(game) => game.wait(),
        }
    }
}

/// One open game.
pub struct Workspace {
    pub root: PathBuf,
    /// The agents of this computer, or `None` until they have been looked for.
    pub agents: Option<Vec<Installed>>,
    pub chat: Option<Chat>,
    /// An agent that waits for the person to say whether they trust the game.
    pub doubt: Option<Doubt>,
    /// The game that the person plays, or the last one.
    pub play: Option<Game>,
    /// What the next request to the agent is about.
    pub pointed: Option<Pointed>,
    /// Programs that are ending.
    closing: Vec<Closing>,
    pub texts: &'static Texts,
    pub game: Snapshot,
    /// The stages, or `None` until ForjIA answers for the first time.
    pub stages: Option<Result<Flow, FlowError>>,
    pub layout: Layout,
    pub pictures: BTreeMap<String, TextureHandle>,
    pub board_file: BoardFile,
    /// Why the last change or reading of the board failed.
    pub board_problem: Option<String>,
    pub camera: Camera,
    /// Whether the camera has to show the whole board in the next frame.
    pub has_to_fit: bool,
    pub tool: Tool,
    pub page: Page,
    pub is_team_open: bool,
    /// Id of the task that is chosen.
    pub chosen: Option<String>,
    /// Id of the task whose card has to be brought to the middle in the next frame.
    pub destination: Option<String>,
    /// A card on the move: the id of its task and where it is now.
    pub moving: Option<(String, Pos2)>,
    /// The line being drawn.
    pub drawing: Option<Stroke>,
    undo: Vec<Edit>,
    board: Board,
}

impl Workspace {
    /// The game in `root` before anything about it is known.
    pub fn new(root: &Path, texts: &'static Texts) -> Self {
        Self {
            // Agents need the whole path. It fails only for an empty one, which is no game.
            root: std::path::absolute(root).unwrap_or_default(),
            agents: None,
            chat: None,
            doubt: None,
            play: None,
            pointed: None,
            closing: Vec::new(),
            texts,
            game: Snapshot::default(),
            stages: None,
            layout: Layout::default(),
            pictures: BTreeMap::new(),
            board_file: BoardFile::default(),
            board_problem: None,
            camera: Camera::default(),
            has_to_fit: true,
            tool: Tool::default(),
            page: Page::default(),
            is_team_open: true,
            chosen: None,
            destination: None,
            moving: None,
            drawing: None,
            undo: Vec::new(),
            board: Board::of(root),
        }
    }

    /// Takes everything that the threads of `watch` have found.
    pub fn receive_all(&mut self, watch: &Watch, context: &Context) {
        while let Ok(news) = watch.news.try_recv() {
            self.receive(news, context);
        }
        if let Some(chat) = &mut self.chat {
            chat.receive_all(context);
        }
        if let Some(pointed) = self.play.as_mut().and_then(Game::receive_all) {
            self.point_at(pointed);
        }
        self.closing.retain(|program| !program.is_over());
    }

    /// Starts the agent that was waiting.
    pub fn start_agent(&mut self, context: &Context) {
        if let Some(doubt) = self.doubt.take() {
            self.chat = Some(Chat::start(&doubt.agent, &self.root, context));
        }
    }

    /// Ends the conversation with the agent.
    pub fn close_chat(&mut self) {
        self.closing.extend(self.chat.take().map(|chat| Closing::Agent(chat.close())));
    }

    /// Opens the game for the person to play it.
    pub fn start_play(&mut self, forjia: &Path, context: &Context) {
        self.close_play();
        self.play = Some(Game::start(forjia, &self.root, context));
    }

    fn close_play(&mut self) {
        self.closing.extend(self.play.take().map(|play| Closing::Game(play.close())));
    }

    /// Closes the game. The program has to wait for these programs before it ends.
    pub fn close(mut self) -> Vec<Closing> {
        self.close_chat();
        self.close_play();
        self.closing
    }

    /// Takes one piece of news.
    pub fn receive(&mut self, news: News, context: &Context) {
        match news {
            News::Game(game) => {
                let was_empty = self.layout.cards.is_empty();
                self.game = *game;
                self.lay_out();
                self.has_to_fit |= was_empty;
            }
            News::Board => self.read_board(),
            News::Stages(stages) => self.stages = Some(stages),
            News::Agents(agents) => self.agents = Some(agents),
            News::Picture(level, picture) => {
                let texture = context.load_texture(&level, picture, TextureOptions::LINEAR);
                self.pictures.insert(level, texture);
            }
        }
    }

    /// The task that is chosen, if it is still in the plan.
    pub fn chosen_task(&self) -> Option<&Task> {
        self.game.plan.task(self.chosen.as_deref()?)
    }

    /// What ForjIA says of a level, if it is known.
    pub fn verdict(&self, level: &str) -> Option<&Verdict> {
        self.stages.as_ref()?.as_ref().ok()?.level(level)
    }

    /// Chooses a task and shows what it is.
    pub fn choose(&mut self, id: &str) {
        self.chosen = Some(id.to_owned());
        self.page = Page::Element;
    }

    /// Takes what the person wants to ask about, and lets them write it.
    pub fn point_at(&mut self, pointed: Pointed) {
        self.pointed = Some(pointed);
        self.page = Page::Agent;
        self.is_team_open = true;
        if let Some(chat) = &mut self.chat {
            chat.wants_to_write = true;
        }
    }

    /// Chooses a task and moves the board until its card is in the middle.
    pub fn go_to(&mut self, id: &str) {
        self.choose(id);
        self.destination = Some(id.to_owned());
    }

    /// Changes the board and its file.
    pub fn edit(&mut self, edit: Edit) {
        if let Some(undo) = self.apply(edit) {
            if self.undo.len() >= MAX_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(undo);
        }
    }

    /// Undoes the last change that this window made to the board.
    pub fn undo(&mut self) {
        if let Some(edit) = self.undo.pop() {
            self.apply(edit);
        }
    }

    /// Whether there is something to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn apply(&mut self, edit: Edit) -> Option<Edit> {
        match self.board.edit(edit) {
            Ok((file, undo)) => {
                self.show_board(file);
                Some(undo)
            }
            Err(error) => {
                self.board_problem = Some(error.to_string());
                None
            }
        }
    }

    fn read_board(&mut self) {
        match self.board.read() {
            Ok(file) => self.show_board(file),
            Err(error) => self.board_problem = Some(error.to_string()),
        }
    }

    fn show_board(&mut self, file: BoardFile) {
        self.board_file = file;
        self.board_problem = None;
        self.lay_out();
    }

    fn lay_out(&mut self) {
        self.layout = Layout::new(&self.game, &self.board_file);
    }
}

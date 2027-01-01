//! The window: a page to open a game, or the game that is open.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, CentralPanel, Context, Frame, Layout, Panel, RichText, Ui};

use crate::canvas;
use crate::outline;
use crate::strips;
use crate::team;
use crate::texts::Texts;
use crate::theme;
use crate::watch::Watch;
use crate::workspace::{Closing, Workspace};

const OUTLINE_WIDTH: f32 = 190.0;
const TEAM_WIDTH: f32 = 320.0;

/// What a menu asks the window to do with the open game.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for a folder and open it.
    OpenFolder,
    /// Open it to play it.
    Play,
    /// Go back to the first page.
    Close,
}

/// The whole program.
pub struct Editor {
    texts: &'static Texts,
    forjia: PathBuf,
    open: Option<(Workspace, Watch)>,
    /// Programs of games that were closed and that are ending.
    closing: Vec<Closing>,
    /// Why the last folder could not be opened.
    problem: Option<String>,
}

impl Editor {
    /// A window with no game. `forjia` is the command that knows the stages of a game.
    pub fn new(forjia: PathBuf, texts: &'static Texts) -> Self {
        Self { texts, forjia, open: None, closing: Vec::new(), problem: None }
    }

    /// Opens the game in a folder, or shows why it cannot. The game that was open stays then.
    pub fn open(&mut self, folder: &Path, context: &Context) {
        let window = context.clone();
        match Watch::start(folder, self.forjia.clone(), move || window.request_repaint()) {
            Ok(watch) => {
                self.close_game();
                self.open = Some((Workspace::new(folder, self.texts), watch));
                self.problem = None;
            }
            Err(error) => self.problem = Some(format!("{}: {error}", self.texts.cannot_open)),
        }
    }

    fn close_game(&mut self) {
        self.closing.retain(|program| !program.is_over());
        if let Some((workspace, _)) = self.open.take() {
            self.closing.extend(workspace.close());
        }
    }

    /// Draws the window and answers to the person.
    pub fn show(&mut self, ui: &mut Ui) {
        let request = match &mut self.open {
            Some((workspace, watch)) => {
                workspace.receive_all(watch, ui.ctx());
                show_workspace(workspace, ui)
            }
            None => self.show_start(ui),
        };
        self.show_problem(ui.ctx());
        match request {
            Some(Request::OpenFolder) => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.open(&folder, ui.ctx());
                }
            }
            Some(Request::Play) => {
                if let Some((workspace, _)) = &mut self.open {
                    workspace.start_play(&self.forjia, ui.ctx());
                }
            }
            Some(Request::Close) => self.close_game(),
            None => {}
        }
    }

    fn show_start(&self, ui: &mut Ui) -> Option<Request> {
        CentralPanel::default()
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.add_space(ui.available_height() * 0.38);
                    strips::anvil(ui, 56.0);
                    ui.add_space(8.0);
                    ui.heading("ForjIA Editor");
                    ui.label(RichText::new(self.texts.start).weak());
                    ui.add_space(8.0);
                    let button = theme::main_button(self.texts.open_folder);
                    ui.add(button).clicked().then_some(Request::OpenFolder)
                })
                .inner
            })
            .inner
    }

    fn show_problem(&mut self, context: &Context) {
        let Some(problem) = &self.problem else { return };
        let mut is_open = true;
        egui::Window::new(self.texts.cannot_open)
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(context, |ui| ui.label(problem));
        if !is_open {
            self.problem = None;
        }
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        self.close_game();
        self.closing.drain(..).for_each(Closing::wait);
    }
}

/// Draws an open game.
pub fn show_workspace(workspace: &mut Workspace, ui: &mut Ui) -> Option<Request> {
    let colors = theme::colors(ui.ctx());
    let plain = Frame::new().fill(colors.panel);
    let bar = plain.inner_margin(egui::Margin::symmetric(12, 6));
    let request = Panel::top("menus").frame(bar).show(ui, |ui| strips::menus(workspace, ui)).inner;
    Panel::top("stages").frame(bar).show(ui, |ui| strips::stages(workspace, ui));
    Panel::bottom("state").frame(bar).show(ui, |ui| strips::state(workspace, ui));
    Panel::left("tools").resizable(false).exact_size(44.0).frame(plain.inner_margin(8)).show(
        ui,
        |ui| {
            strips::tools(workspace, ui);
        },
    );
    Panel::left("outline")
        .default_size(OUTLINE_WIDTH)
        .frame(plain)
        .show(ui, |ui| outline::show(workspace, ui));
    if workspace.is_team_open {
        Panel::right("team")
            .default_size(TEAM_WIDTH)
            .frame(plain.inner_margin(egui::Margin { top: 0, ..egui::Margin::from(team::PADDING) }))
            .show(ui, |ui| team::show(workspace, ui));
    }
    CentralPanel::default()
        .frame(Frame::new().fill(colors.board))
        .show(ui, |ui| canvas::show(workspace, ui));
    request
}

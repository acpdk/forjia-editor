//! The window: a page to open a game, or the game that is open.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, CentralPanel, Color32, Context, Frame, Layout, Panel, RichText, Ui,
};

use crate::canvas;
use crate::outline;
use crate::strips;
use crate::team;
use crate::texts::Texts;
use crate::theme;
use crate::watch::Watch;
use crate::workspace::Workspace;

const OUTLINE_WIDTH: f32 = 190.0;
const TEAM_WIDTH: f32 = 290.0;

/// What a menu asks the window to do with the open game.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for a folder and open it.
    OpenFolder,
    /// Go back to the first page.
    Close,
}

/// The whole program.
pub struct Editor {
    texts: &'static Texts,
    forjia: PathBuf,
    open: Option<(Workspace, Watch)>,
    /// Why the last folder could not be opened.
    problem: Option<String>,
}

impl Editor {
    /// A window with no game. `forjia` is the command that knows the stages of a game.
    pub fn new(forjia: PathBuf, texts: &'static Texts) -> Self {
        Self { texts, forjia, open: None, problem: None }
    }

    /// Opens the game in a folder, or shows why it cannot. The game that was open stays then.
    pub fn open(&mut self, folder: &Path, context: &Context) {
        let window = context.clone();
        match Watch::start(folder, self.forjia.clone(), move || window.request_repaint()) {
            Ok(watch) => {
                self.open = Some((Workspace::new(folder, self.texts), watch));
                self.problem = None;
            }
            Err(error) => self.problem = Some(format!("{}: {error}", self.texts.cannot_open)),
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
            Some(Request::Close) => self.open = None,
            None => {}
        }
    }

    fn show_start(&self, ui: &mut Ui) -> Option<Request> {
        CentralPanel::default()
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.add_space(ui.available_height() * 0.38);
                    ui.heading("ForjIA Editor");
                    ui.label(RichText::new(self.texts.start).color(theme::SOFT_INK));
                    ui.add_space(8.0);
                    let button = egui::Button::new(
                        RichText::new(self.texts.open_folder).font(theme::strong(theme::TEXT)),
                    );
                    ui.add(button.fill(theme::ORANGE)).clicked().then_some(Request::OpenFolder)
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
}

/// Draws an open game.
pub fn show_workspace(workspace: &mut Workspace, ui: &mut Ui) -> Option<Request> {
    let bar = Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(8, 4));
    let request = Panel::top("menus").frame(bar).show(ui, |ui| strips::menus(workspace, ui)).inner;
    let white = Frame::new().fill(Color32::WHITE);
    Panel::top("stages")
        .frame(white.inner_margin(egui::Margin::symmetric(12, 4)))
        .show(ui, |ui| strips::stages(workspace, ui));
    Panel::bottom("state").frame(bar).show(ui, |ui| strips::state(workspace, ui));
    Panel::left("tools").resizable(false).exact_size(36.0).frame(bar.inner_margin(4)).show(
        ui,
        |ui| {
            strips::tools(workspace, ui);
        },
    );
    Panel::left("outline")
        .default_size(OUTLINE_WIDTH)
        .frame(white)
        .show(ui, |ui| outline::show(workspace, ui));
    if workspace.is_team_open {
        Panel::right("team")
            .default_size(TEAM_WIDTH)
            .frame(white.inner_margin(12))
            .show(ui, |ui| team::show(workspace, ui));
    }
    CentralPanel::default()
        .frame(Frame::new().fill(theme::BOARD))
        .show(ui, |ui| canvas::show(workspace, ui));
    request
}

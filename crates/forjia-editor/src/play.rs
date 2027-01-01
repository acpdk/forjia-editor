//! The game that the person plays from the window, and what directs it.

use std::path::Path;

use eframe::egui::{Context, Label, RichText, Ui};
use forjia_play::{Closing, End, Event, Failure, Order, Place, Proof, Session};

use crate::editor::Request;
use crate::pointed::Pointed;
use crate::team::soft;
use crate::texts::Texts;
use crate::theme;
use crate::workspace::Workspace;

/// Space at each side of the name of a button.
const BUTTON_AIR: f32 = 10.0;

/// A game that was opened from the window.
pub struct Game {
    session: Session,
    stage: Stage,
    /// Whether the last click of the person on the game was on nothing.
    missed: bool,
}

enum Stage {
    /// ForjIA builds and checks it.
    Preparing,
    Playing(Place),
    /// What was played is being repeated.
    Checking,
    Over(End),
}

impl Game {
    /// Opens the game of a folder.
    pub fn start(forjia: &Path, root: &Path, context: &Context) -> Self {
        let window = context.clone();
        Self::with(Session::start(forjia, root, move || window.request_repaint()))
    }

    /// A game in a session that is already there.
    pub fn with(session: Session) -> Self {
        Self { session, stage: Stage::Preparing, missed: false }
    }

    /// Takes what has happened in the game. Returns the last thing that the person pointed at.
    pub fn receive_all(&mut self) -> Option<Pointed> {
        let mut last = None;
        while let Ok(event) = self.session.events.try_recv() {
            self.stage = match event {
                Event::At(place) => {
                    self.missed = false;
                    Stage::Playing(place)
                }
                // Nobody points at a game that goes on, so that line is of its rules.
                Event::Pointed(_) if !self.is_paused() => continue,
                Event::Pointed(pointed) => {
                    let found = Pointed::in_game(pointed);
                    self.missed = found.is_none();
                    last = found.or(last);
                    continue;
                }
                Event::Checking => Stage::Checking,
                Event::Over(end) => Stage::Over(end),
            };
        }
        last
    }

    fn is_paused(&self) -> bool {
        matches!(&self.stage, Stage::Playing(place) if place.paused)
    }

    /// Starts to close the game.
    pub fn close(self) -> Closing {
        self.session.close()
    }
}

/// The button that opens the game, or what directs the one that is open. They go from the right.
pub fn controls(workspace: &Workspace, ui: &mut Ui) -> Option<Request> {
    let texts = workspace.texts;
    // The bar of the menus has buttons without air.
    ui.spacing_mut().button_padding.x = BUTTON_AIR;
    let Some(game) = &workspace.play else { return play_button(texts, ui) };
    let order = |ui: &mut Ui, name: &str, order: Order| {
        if ui.button(name).clicked() {
            game.session.order(order);
        }
    };
    match &game.stage {
        Stage::Preparing => {
            order(ui, texts.cancel, Order::Close);
            ui.label(soft(texts.preparing)).on_hover_text(texts.preparing_is_long);
            ui.spinner();
        }
        Stage::Playing(place) => {
            order(ui, texts.close_play, Order::Close);
            if place.paused {
                // In the place of Pause, so that two clicks there do not play a tick by mistake.
                order(ui, texts.resume, Order::Resume);
                order(ui, texts.one_tick, Order::Step);
                ui.label(soft(&format!("{} {}", texts.paused_at, place.tick)));
                if place.can_point {
                    let hint = if game.missed { texts.nothing_there } else { texts.click_to_point };
                    ui.add(Label::new(soft(hint)).truncate());
                }
            } else {
                order(ui, texts.pause, Order::Pause);
                ui.label(soft(texts.playing));
            }
        }
        Stage::Checking => {
            // Playing again stops it.
            let request = play_button(texts, ui);
            ui.label(soft(texts.checking));
            ui.spinner();
            return request;
        }
        Stage::Over(end) => {
            let request = play_button(texts, ui);
            show_end(end, texts, ui);
            return request;
        }
    }
    None
}

fn play_button(texts: &Texts, ui: &mut Ui) -> Option<Request> {
    ui.add(theme::main_button(texts.play)).clicked().then_some(Request::Play)
}

fn show_end(end: &End, texts: &Texts, ui: &mut Ui) {
    let (text, detail) = match end {
        End::Cancelled => return,
        End::Saved(file, proof) => {
            let text = match proof {
                Proof::Same => texts.play_same.to_owned(),
                Proof::Part(tick) => format!("{} {tick}", texts.play_part),
                Proof::Different => texts.play_different.to_owned(),
                Proof::Unknown(reason) => format!("{} {reason}", texts.play_unknown),
            };
            (text, file.display().to_string())
        }
        End::Failed(Failure::Told(reason)) => {
            let first = reason.lines().next().unwrap_or_default();
            (format!("{}: {first}", texts.game_failed), reason.clone())
        }
        End::Failed(Failure::NoForjia) => (texts.no_forjia.to_owned(), texts.no_forjia.to_owned()),
        End::Failed(Failure::OldForjia) => {
            (texts.old_forjia.to_owned(), texts.old_forjia.to_owned())
        }
        End::Failed(Failure::Stuck) => (texts.stuck.to_owned(), texts.stuck.to_owned()),
    };
    let colors = theme::colors(ui.ctx());
    let is_good = matches!(end, End::Saved(_, Proof::Same | Proof::Part(_)));
    let color = if is_good { colors.soft_ink } else { colors.red };
    ui.add(Label::new(RichText::new(text).color(color)).truncate()).on_hover_text(detail);
}

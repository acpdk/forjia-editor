//! What the person points at, in the game or on the board, to ask the agent for a change about it.

use eframe::egui::{Align, ComboBox, Frame, Label, Layout, Margin, RichText, ScrollArea, Ui};
use forjia_agent::{one_line, short};

use crate::question::visible;
use crate::team::soft;
use crate::texts::Texts;
use crate::theme;

/// The game chooses its names, and a long one would hide what the person wrote.
const LONGEST_NAME: usize = 100;
/// Things at one place. More say little.
const MOST_THINGS: usize = 8;
/// So that what a game says leaves room for the conversation.
const TOLD_HEIGHT: f32 = 130.0;

/// What a request is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Pointed {
    /// Something of the game while it was paused: what was there, and which one is meant.
    Thing { place: forjia_play::Pointed, chosen: usize },
    /// A task of the plan.
    Task { id: String, title: String },
}

impl Pointed {
    /// What is at a place of the game, if there is something. At first it is what is seen there.
    pub fn in_game(mut place: forjia_play::Pointed) -> Option<Self> {
        place.things.truncate(MOST_THINGS);
        (!place.things.is_empty()).then_some(Self::Thing { place, chosen: 0 })
    }

    /// What the agent is told.
    pub fn describe(&self, texts: &Texts) -> String {
        let (title, lines) = match self {
            Self::Thing { place, chosen } => {
                let mut lines =
                    vec![(texts.scene, name(&place.scene)), ("tick", place.tick.to_string())];
                if let Some(thing) = place.things.get(*chosen) {
                    lines.push((texts.entity, name(&thing.entity)));
                    if !thing.tags.is_empty() {
                        lines.push((texts.tags, names(thing.tags.iter())));
                    }
                    let [x, y, z] = thing.place;
                    lines.push((texts.place, name(&format!("{x}, {y}, {z}"))));
                }
                let others = place.things.iter().enumerate().filter(|(it, _)| it != chosen);
                let others = names(others.map(|(_, thing)| &thing.entity));
                if !others.is_empty() {
                    lines.push((texts.behind, others));
                }
                (texts.pointed_in_game, lines)
            }
            Self::Task { id, title } => {
                let task = format!("{} ({})", name(id), name(title));
                (texts.pointed_on_board, vec![(texts.task_of_plan, task)])
            }
        };
        let lines = lines.iter().map(|(what, value)| format!("\n- {what}: {value}"));
        format!("{title}{}", lines.collect::<String>())
    }
}

/// A name as it is shown and sent: in one line and not too long.
fn name(text: &str) -> String {
    short(&one_line(text), LONGEST_NAME)
}

fn names<'a>(all: impl Iterator<Item = &'a String>) -> String {
    all.take(MOST_THINGS).map(|it| name(it)).collect::<Vec<_>>().join(", ")
}

/// Shows what the next request is about, and all that the agent will be told of it. The person can mean
/// something else that is there, or nothing.
pub fn show(pointed: &mut Option<Pointed>, texts: &Texts, ui: &mut Ui) {
    let Some(about) = pointed else { return };
    let frame = Frame::new()
        .fill(theme::colors(ui.ctx()).chosen)
        .corner_radius(theme::CORNER)
        .inner_margin(Margin::symmetric(8, 4));
    let shown = frame.show(ui, |ui| {
        let row = Layout::right_to_left(Align::Center);
        let buttons = |ui: &mut Ui| {
            let forget = ui.button(texts.forget).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(soft(texts.about));
                what(about, texts, ui);
            });
            forget
        };
        let forget = ui.horizontal(|ui| ui.with_layout(row, buttons).inner).inner;
        let told = about.describe(texts);
        ScrollArea::vertical().id_salt("told").max_height(TOLD_HEIGHT).show(ui, |ui| {
            ui.add(Label::new(soft(&visible(&told, ui))).wrap());
        });
        forget
    });
    if shown.inner {
        *pointed = None;
    }
    ui.add_space(6.0);
}

fn what(about: &mut Pointed, texts: &Texts, ui: &mut Ui) {
    let strong =
        |text: &str, ui: &Ui| RichText::new(visible(text, ui)).font(theme::strong(theme::TEXT));
    match about {
        Pointed::Task { id, .. } => {
            ui.add(Label::new(strong(&texts.task(&name(id)), ui)).truncate());
        }
        Pointed::Thing { place, chosen } => {
            let now = place.things.get(*chosen).map(|it| name(&it.entity)).unwrap_or_default();
            let now = strong(&now, ui);
            if place.things.len() < 2 {
                ui.add(Label::new(now).truncate());
            } else {
                let list = ComboBox::from_id_salt("pointed").selected_text(now).truncate();
                list.show_ui(ui, |ui| {
                    for (index, thing) in place.things.iter().enumerate() {
                        let text = name(&thing.entity);
                        ui.selectable_value(chosen, index, visible(&text, ui));
                    }
                });
            }
        }
    }
}

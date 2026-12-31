//! The page of the agent: start one, ask it for something and answer to what it asks.

use std::path::Path;

use eframe::egui::{
    Align, Button, CentralPanel, Context, Frame, Key, KeyboardShortcut, Layout, Margin, Modifiers,
    Panel, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};
use forjia_agent::{
    Answer, AnswerKind, Conversation, Entry, Installed, Pending, Session, State, Step, StepState,
    TurnEnd, known_names,
};
use forjia_project::Status;

use crate::strips::paint_mark;
use crate::team::soft;
use crate::texts::Texts;
use crate::theme;
use crate::workspace::Workspace;

/// Height that a command or a change takes before it scrolls.
const DETAIL_HEIGHT: f32 = 180.0;
const REQUEST_ROWS: usize = 3;

/// A conversation with an agent that is running.
pub struct Chat {
    pub talk: Conversation,
    name: String,
    session: Session,
    /// What the person is writing.
    draft: String,
}

/// What the person did in the page.
enum Act {
    Ask,
    Answer(u64, String),
    Stop,
    Close,
}

impl Chat {
    /// Starts an agent in the folder of the game.
    pub fn start(agent: &Installed, root: &Path, context: &Context) -> Self {
        let window = context.clone();
        let session = Session::start(agent.clone(), root, move || window.request_repaint());
        Self::with(agent.name.clone(), session)
    }

    /// A conversation in a session that is already there.
    pub fn with(name: String, session: Session) -> Self {
        Self { talk: Conversation::default(), name, session, draft: String::new() }
    }

    /// Takes everything that the agent has done.
    pub fn receive_all(&mut self) {
        while let Ok(event) = self.session.events.try_recv() {
            self.talk.receive(event);
        }
    }

    /// Ends the agent and waits until it is gone.
    pub fn finish(self) {
        self.session.finish();
    }

    fn can_ask(&self) -> bool {
        self.talk.state == State::Idle && !self.draft.trim().is_empty()
    }

    fn ask(&mut self) {
        if self.can_ask() {
            let text = std::mem::take(&mut self.draft);
            self.session.ask(text.trim());
            self.talk.ask(text.trim());
        }
    }
}

/// Draws the page.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let Some(chat) = &mut workspace.chat else {
        let chosen = choose(workspace.agents.as_deref(), texts, ui);
        if let Some(agent) = chosen {
            workspace.chat = Some(Chat::start(&agent, &workspace.root, ui.ctx()));
        }
        return;
    };
    let mut act = heading(chat, texts, ui);
    let below = Frame::new().inner_margin(Margin { top: 8, ..Margin::ZERO });
    let asked = Panel::bottom("request").show_separator_line(false).frame(below);
    act = act.or(asked.show(ui, |ui| request(chat, texts, ui)).inner);
    if let Some(question) = chat.talk.questions.first() {
        let answer = Panel::bottom("question").show_separator_line(false).frame(below);
        act = act.or(answer.show(ui, |ui| ask_person(question, texts, ui)).inner);
    }
    CentralPanel::no_frame().show(ui, |ui| {
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for (place, entry) in chat.talk.entries.iter().enumerate() {
                ui.push_id(place, |ui| show_entry(entry, &chat.name, texts, ui));
            }
        });
    });
    match act {
        Some(Act::Ask) => chat.ask(),
        Some(Act::Answer(question, answer)) => {
            chat.session.answer(question, &answer);
            // At once, so that a second click does not answer the next question.
            chat.talk.receive(forjia_agent::Event::QuestionGone(question));
        }
        Some(Act::Stop) => {
            chat.session.stop();
            chat.talk.questions.clear();
        }
        Some(Act::Close) => workspace.chat = None,
        None => {}
    }
}

fn choose(agents: Option<&[Installed]>, texts: &Texts, ui: &mut Ui) -> Option<Installed> {
    let Some(agents) = agents else {
        ui.spinner();
        return None;
    };
    if agents.is_empty() {
        ui.label(soft(texts.no_agents));
        for name in known_names() {
            ui.label(name);
        }
        return None;
    }
    ui.label(soft(texts.choose_agent));
    ui.add_space(6.0);
    let mut chosen = None;
    for agent in agents {
        let button = ui.add_sized([ui.available_width(), 26.0], Button::new(&agent.name));
        if button.on_hover_text(agent.program.display().to_string()).clicked() {
            chosen = Some(agent.clone());
        }
    }
    chosen
}

fn heading(chat: &Chat, texts: &Texts, ui: &mut Ui) -> Option<Act> {
    let close = ui.horizontal(|ui| {
        ui.label(RichText::new(&chat.name).font(theme::strong(theme::TEXT)));
        match &chat.talk.state {
            State::Starting => ui.label(soft(texts.starting)),
            State::Idle => ui.label(soft(texts.idle)),
            State::Working => {
                ui.label(RichText::new(texts.working).color(theme::colors(ui.ctx()).gold_text))
            }
            State::Closed(_) => {
                ui.label(RichText::new(texts.agent_closed).color(theme::colors(ui.ctx()).red))
            }
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.button(texts.close_agent).clicked().then_some(Act::Close)
        })
        .inner
    });
    if let State::Closed(Some(reason)) = &chat.talk.state {
        ScrollArea::vertical().id_salt("reason").max_height(DETAIL_HEIGHT).show(ui, |ui| {
            ui.label(RichText::new(reason).color(theme::colors(ui.ctx()).red));
        });
    }
    close.inner
}

fn request(chat: &mut Chat, texts: &Texts, ui: &mut Ui) -> Option<Act> {
    if matches!(chat.talk.state, State::Closed(_)) {
        return None;
    }
    let field = TextEdit::multiline(&mut chat.draft)
        .hint_text(texts.request)
        .margin(Margin::same(8))
        .desired_rows(REQUEST_ROWS)
        .desired_width(f32::INFINITY)
        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
    let field = ui.add(field);
    let has_pressed = field.has_focus()
        && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift);
    let row = Layout::right_to_left(Align::Center);
    let size = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
    let button = ui.allocate_ui_with_layout(size, row, |ui| {
        if chat.talk.state == State::Working {
            ui.button(texts.stop).clicked().then_some(Act::Stop)
        } else {
            let send = ui.add_enabled(chat.can_ask(), theme::main_button(texts.send));
            send.clicked().then_some(Act::Ask)
        }
    });
    button.inner.or((has_pressed && chat.can_ask()).then_some(Act::Ask))
}

/// What the agent asks to do, whole, and the answers that it accepts.
fn ask_person(question: &Pending, texts: &Texts, ui: &mut Ui) -> Option<Act> {
    let colors = theme::colors(ui.ctx());
    let frame = Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0, colors.gold))
        .inner_margin(10)
        .corner_radius(theme::CORNER);
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(soft(texts.asks));
            ui.label(RichText::new(&question.step.title).font(theme::strong(theme::TEXT)));
            detail(&question.step, ui);
            ui.add_space(4.0);
            if question.answers.is_empty() {
                ui.label(RichText::new(texts.cannot_answer).color(colors.red));
            }
            let mut act = None;
            ui.horizontal_wrapped(|ui| {
                for answer in &question.answers {
                    let button = ui.button(name_of(answer, &question.answers, texts));
                    if button.on_hover_text(&answer.name).clicked() {
                        act = Some(Act::Answer(question.id, answer.id.clone()));
                    }
                }
            });
            act
        })
        .inner
}

/// What agents call an answer when it does no more than its kind says.
const USUAL_NAMES: [&str; 4] = ["always allow", "allow always", "always reject", "reject always"];

/// The editor's own words, unless two answers would have the same or one may do something wider.
fn name_of<'a>(answer: &'a Answer, all: &[Answer], texts: &Texts) -> &'a str {
    let is_only = all.iter().filter(|other| other.kind == answer.kind).count() == 1;
    // "Always" may be every command or only this one: the words of the agent tell it.
    let is_plain = matches!(answer.kind, AnswerKind::Allow | AnswerKind::Refuse)
        || USUAL_NAMES.contains(&answer.name.to_lowercase().as_str());
    if is_only && is_plain { texts.answer(answer.kind) } else { &answer.name }
}

fn show_entry(entry: &Entry, name: &str, texts: &Texts, ui: &mut Ui) {
    match entry {
        Entry::Person(text) => said(texts.you, text, ui),
        Entry::Agent(text) => said(name, text, ui),
        Entry::Step(step) => show_step(step, ui),
        Entry::End(end) => {
            let text = match end {
                TurnEnd::Done => return,
                TurnEnd::Stopped => texts.stopped.to_owned(),
                TurnEnd::Limit => texts.limit.to_owned(),
                TurnEnd::Refused => texts.refused.to_owned(),
                TurnEnd::Failed(why) => format!("{}: {why}", texts.failed),
            };
            ui.label(RichText::new(text).color(theme::colors(ui.ctx()).red));
        }
    }
    ui.add_space(6.0);
}

fn said(who: &str, text: &str, ui: &mut Ui) {
    ui.label(
        RichText::new(who)
            .font(theme::strong(theme::SMALL_TEXT))
            .color(theme::colors(ui.ctx()).soft_ink),
    );
    ui.label(text);
}

fn show_step(step: &Step, ui: &mut Ui) {
    let mark = match step.state {
        StepState::Waiting => Status::Todo,
        StepState::Running => Status::Doing,
        StepState::Done => Status::Done,
        StepState::Failed => Status::Failed,
    };
    ui.horizontal_top(|ui| {
        paint_mark(ui, mark);
        if step.detail.is_empty() {
            ui.add(eframe::egui::Label::new(soft(&step.title)).wrap());
        } else {
            ui.collapsing(soft(&step.title), |ui| detail(step, ui));
        }
    });
}

fn detail(step: &Step, ui: &mut Ui) {
    if step.detail.is_empty() {
        return;
    }
    ScrollArea::both().id_salt(&step.id).max_height(DETAIL_HEIGHT).show(ui, |ui| {
        let text = RichText::new(&step.detail).monospace();
        ui.add(eframe::egui::Label::new(text).extend());
    });
}

//! The page of the agent: start one, ask it for something and answer to what it asks.

use std::path::{Path, PathBuf};

use eframe::egui::{
    Align, Button, CentralPanel, Context, Frame, Key, KeyboardShortcut, Label, Layout, Margin,
    Modifiers, Panel, RichText, ScrollArea, TextEdit, Ui, Vec2,
};
use forjia_agent::{
    Closing, Conversation, Entry, Installed, Session, State, Step, StepState, TurnEnd, clean,
    known_names, orders_in,
};
use forjia_project::Status;

use crate::pointed::{self, Pointed};
use crate::question::{self, DETAIL_HEIGHT, detail, settled, visible};
use crate::strips::paint_mark;
use crate::team::soft;
use crate::texts::Texts;
use crate::theme;
use crate::workspace::Workspace;

/// Events of the agent taken in a frame, so that one that never stops talking does not stop the window.
const EVENTS_IN_A_FRAME: usize = 500;
const REQUEST_ROWS: usize = 3;
/// What ForjIA understands as the order to go on with the whole game. Any other request ends when it
/// is done. It is the same in every language.
const GO_ON: &str = "Continue the ForjIA run.";

/// A conversation with an agent that is running.
pub struct Chat {
    pub talk: Conversation,
    name: String,
    session: Session,
    /// What the person is writing.
    draft: String,
    /// Whether what they write next goes to the request.
    pub wants_to_write: bool,
    /// The question whose end the person has had in sight.
    read: Option<u64>,
}

/// What the person did in the page.
enum Act {
    Ask,
    GoOn,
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
        Self {
            talk: Conversation::default(),
            name,
            session,
            draft: String::new(),
            wants_to_write: true,
            read: None,
        }
    }

    /// Takes what the agent has done. What does not fit in this frame waits for the next one.
    pub fn receive_all(&mut self, context: &Context) {
        for _ in 0..EVENTS_IN_A_FRAME {
            let Ok(event) = self.session.events.try_recv() else { return };
            self.talk.receive(event);
        }
        context.request_repaint();
    }

    /// Starts to end the agent.
    pub fn close(self) -> Closing {
        self.session.close()
    }

    fn can_ask(&self) -> bool {
        self.talk.state == State::Idle && !self.draft.trim().is_empty()
    }

    /// Sends what the person wrote, and what it is about, which they have seen over it.
    fn ask(&mut self, pointed: &mut Option<Pointed>, texts: &Texts) {
        if self.can_ask() {
            let mut text = std::mem::take(&mut self.draft).trim().to_owned();
            if let Some(pointed) = pointed.take() {
                text = format!("{text}\n\n{}", pointed.describe(texts));
            }
            self.send(&text);
        }
    }

    fn send(&mut self, text: &str) {
        self.session.ask(text);
        self.talk.ask(text);
    }
}

/// Draws the page.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let goes_on_by_itself = matches!(&workspace.stages, Some(Ok(flow)) if flow.goes_on_by_itself());
    let Some(chat) = &mut workspace.chat else {
        pointed::show(&mut workspace.pointed, texts, ui);
        match &workspace.doubt {
            Some(doubt) => match ask_trust(doubt, texts, ui) {
                Some(true) => workspace.start_agent(ui.ctx()),
                Some(false) => workspace.doubt = None,
                None => {}
            },
            None => {
                if let Some(agent) = choose(workspace.agents.as_deref(), texts, ui) {
                    let orders = orders_in(&workspace.root);
                    let is_plain = orders.is_empty();
                    workspace.doubt = Some(Doubt { agent, orders });
                    if is_plain {
                        workspace.start_agent(ui.ctx());
                    }
                }
            }
        }
        return;
    };
    let mut act = heading(chat, texts, ui);
    let below = Frame::new().inner_margin(Margin { top: 8, ..Margin::ZERO });
    let asked = Panel::bottom("request").show_separator_line(false).frame(below);
    let asks = asked.show(ui, |ui| {
        pointed::show(&mut workspace.pointed, texts, ui);
        request(chat, goes_on_by_itself, texts, ui)
    });
    act = act.or(asks.inner);
    if let Some(question) = chat.talk.questions.first() {
        let answer = Panel::bottom("question").show_separator_line(false).frame(below);
        let shown = answer.show(ui, |ui| question::show(question, &mut chat.read, texts, ui));
        act = act.or(shown.inner.map(|answer| Act::Answer(question.id, answer)));
    }
    CentralPanel::no_frame().show(ui, |ui| {
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for (place, entry) in chat.talk.entries.iter().enumerate() {
                ui.push_id(place, |ui| show_entry(entry, &chat.name, texts, ui));
            }
        });
    });
    match act {
        Some(Act::Ask) => chat.ask(&mut workspace.pointed, texts),
        // What the person was writing or pointing at stays for their next request.
        Some(Act::GoOn) => chat.send(GO_ON),
        Some(Act::Answer(question, answer)) => {
            chat.session.answer(question, &answer);
            // At once, so that a second click does not answer it twice.
            chat.talk.receive(forjia_agent::Event::QuestionGone(question));
        }
        Some(Act::Stop) => {
            chat.session.stop();
            chat.talk.questions.clear();
        }
        Some(Act::Close) => workspace.close_chat(),
        None => {}
    }
}

/// An agent that may obey what the folder of the game brings, before it is started.
pub struct Doubt {
    pub agent: Installed,
    orders: Vec<PathBuf>,
}

/// Whether the person trusts who made the game, once they have said it.
fn ask_trust(doubt: &Doubt, texts: &Texts, ui: &mut Ui) -> Option<bool> {
    ui.label(texts.brings_orders);
    ui.add_space(6.0);
    for path in &doubt.orders {
        ui.label(soft(&visible(&clean(&path.display().to_string()), ui)));
    }
    ui.add_space(6.0);
    let is_settled = settled("trust", &doubt.agent.name, ui);
    ui.horizontal_wrapped(|ui| {
        let start = ui.add_enabled(is_settled, Button::new(texts.start_anyway));
        let back = ui.button(texts.go_back);
        if back.clicked() { Some(false) } else { start.clicked().then_some(true) }
    })
    .inner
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

fn request(chat: &mut Chat, goes_on_by_itself: bool, texts: &Texts, ui: &mut Ui) -> Option<Act> {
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
    if std::mem::take(&mut chat.wants_to_write) {
        field.request_focus();
    }
    let has_pressed = field.has_focus()
        && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift);
    let row = Layout::right_to_left(Align::Center);
    let size = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
    let button = ui.allocate_ui_with_layout(size, row, |ui| {
        let is_working = chat.talk.state == State::Working;
        // They take the place of each other, so a second click on one could press the other.
        let is_settled = settled("request", is_working, ui);
        ui.push_id(is_working, |ui| {
            if is_working {
                let stop = ui.add_enabled(is_settled, Button::new(texts.stop));
                stop.clicked().then_some(Act::Stop)
            } else {
                let can_send = is_settled && chat.can_ask();
                let send = ui.add_enabled(can_send, theme::main_button(texts.send));
                let goes_on = goes_on_by_itself && {
                    let can_go_on = is_settled && chat.talk.state == State::Idle;
                    let go_on = ui.add_enabled(can_go_on, Button::new(texts.go_on));
                    go_on.on_hover_text(texts.go_on_is_long).clicked()
                };
                if goes_on { Some(Act::GoOn) } else { send.clicked().then_some(Act::Ask) }
            }
        })
        .inner
    });
    button.inner.or((has_pressed && chat.can_ask()).then_some(Act::Ask))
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
        let title = visible(&step.title, ui);
        if step.shown.is_empty() && step.input.is_empty() {
            ui.add(Label::new(soft(&title)).wrap());
        } else {
            ui.collapsing(soft(&title), |ui| {
                ScrollArea::vertical().max_height(DETAIL_HEIGHT).show(ui, |ui| detail(step, ui));
            });
        }
    });
}

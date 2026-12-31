//! What an agent asks to do, and the answers of the person. A click can never answer to something
//! that the person has not had the time and the place to read.

use std::borrow::Cow;
use std::fmt::Debug;
use std::hash::Hash;
use std::time::Duration;

use eframe::egui::{Button, Frame, Id, Label, RichText, ScrollArea, Stroke, Ui};
use forjia_agent::{Answer, AnswerKind, Pending, Step};

use crate::team::soft;
use crate::texts::Texts;
use crate::theme;

/// Height that a command or a change takes before it scrolls.
pub const DETAIL_HEIGHT: f32 = 180.0;
/// Seconds that buttons do nothing after what they are about changes under the pointer.
const PAUSE: f64 = 0.6;

/// Shows a question and gives the answer that the person has chosen. `read` keeps the question
/// whose end the person has had in sight; until then, it can only be refused.
pub fn show(
    question: &Pending,
    read: &mut Option<u64>,
    texts: &Texts,
    ui: &mut Ui,
) -> Option<String> {
    let colors = theme::colors(ui.ctx());
    let frame = Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0, colors.gold))
        .inner_margin(10)
        .corner_radius(theme::CORNER);
    let is_settled = settled("question", question.id, ui);
    // Each question has its own place in the memory of the window: if not, one could start scrolled
    // to its end, because the one before was.
    let content = |ui: &mut Ui| {
        ui.set_width(ui.available_width());
        ui.label(soft(texts.asks));
        if show_whole(&question.step, ui) {
            *read = Some(question.id);
        }
        ui.add_space(4.0);
        let is_read = *read == Some(question.id);
        if let Some(warning) = warning(question, is_read, texts) {
            ui.label(RichText::new(warning).color(colors.red));
        }
        answers(question, is_settled, is_read, texts, ui)
    };
    ui.push_id(question.id, |ui| frame.show(ui, content).inner).inner
}

/// Shows the title and all the detail of what is asked. Whether its end is in sight.
fn show_whole(step: &Step, ui: &mut Ui) -> bool {
    let area = ScrollArea::vertical().max_height(DETAIL_HEIGHT).show(ui, |ui| {
        let title = visible(&step.title, ui).into_owned();
        ui.add(Label::new(RichText::new(title).font(theme::strong(theme::TEXT))).wrap());
        detail(step, ui);
    });
    let end = area.inner_rect.top() - area.state.clamped_offset().y + area.content_size.y;
    end <= area.inner_rect.bottom().min(ui.clip_rect().bottom()) + 1.0
}

fn warning(question: &Pending, is_read: bool, texts: &Texts) -> Option<&'static str> {
    if question.answers.is_empty() {
        Some(texts.cannot_answer)
    } else if question.step.is_blank() {
        Some(texts.asks_nothing)
    } else {
        (!is_read).then_some(texts.read_to_the_end)
    }
}

fn answers(
    question: &Pending,
    is_settled: bool,
    is_read: bool,
    texts: &Texts,
    ui: &mut Ui,
) -> Option<String> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        for answer in &question.answers {
            let is_no = matches!(answer.kind, AnswerKind::Refuse | AnswerKind::RefuseAlways);
            let name = visible(&name_of(answer, &question.answers, texts), ui).into_owned();
            let button = ui.add_enabled(is_settled && (is_no || is_read), Button::new(name).wrap());
            if button.clicked() {
                chosen = Some(answer.id.clone());
            }
        }
    });
    chosen
}

/// What agents call an answer when it does no more than its kind says.
const USUAL_NAMES: [(AnswerKind, &[&str]); 4] = [
    (AnswerKind::Allow, &["allow", "allow once", "yes", "approve", "accept"]),
    (AnswerKind::AllowAlways, &["always allow", "allow always"]),
    (AnswerKind::Refuse, &["reject", "reject once", "refuse", "deny", "no"]),
    (AnswerKind::RefuseAlways, &["always reject", "reject always"]),
];

/// What the answer does, in the words of the editor, and the words of the agent when they may say
/// something more, such as how far it reaches.
fn name_of(answer: &Answer, all: &[Answer], texts: &Texts) -> String {
    let is_only = all.iter().filter(|other| other.kind == answer.kind).count() == 1;
    let name = answer.name.to_lowercase();
    let is_usual = USUAL_NAMES
        .iter()
        .any(|(kind, names)| *kind == answer.kind && names.contains(&name.as_str()));
    let own = texts.answer(answer.kind);
    if is_only && is_usual { own.to_owned() } else { format!("{own}: {}", answer.name) }
}

/// What a step was given and what the agent shows of it, in lines that never leave the window.
pub fn detail(step: &Step, ui: &mut Ui) {
    for text in [&step.input, &step.shown] {
        if !text.is_empty() {
            let text = visible(text.trim_end_matches('\n'), ui).into_owned();
            ui.add(Label::new(RichText::new(text).monospace()).wrap());
        }
    }
}

/// `text` with the code of each letter that the font does not have. Without it all of them would
/// look the same, and so would two names.
pub fn visible<'a>(text: &'a str, ui: &Ui) -> Cow<'a, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    let font = theme::strong(theme::TEXT);
    ui.ctx().fonts_mut(|fonts| {
        let mut has = |letter: char| letter.is_ascii() || fonts.has_glyph(&font, letter);
        if text.chars().all(&mut has) {
            return Cow::Borrowed(text);
        }
        let mut out = String::new();
        for letter in text.chars() {
            if has(letter) {
                out.push(letter);
            } else {
                out.extend(letter.escape_unicode());
            }
        }
        Cow::Owned(out)
    })
}

/// Whether `what` has been the same for long enough for a click to be about it. `place` names
/// where it is shown.
pub fn settled(place: &str, what: impl Hash + Debug, ui: &Ui) -> bool {
    let now = ui.input(|input| input.time);
    let what = Id::unique(what);
    let since = ui.data_mut(|data| {
        let last = data.get_temp_mut_or(Id::unique(place), (what, now));
        if last.0 != what {
            *last = (what, now);
        }
        last.1
    });
    let left = since + PAUSE - now;
    if left > 0.0 {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
    }
    left <= 0.0
}

//! The right panel: what the team does, what the chosen task is, or an agent.

use eframe::egui::{Align2, RichText, Role, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetInfo};
use forjia_board::Edit;
use forjia_project::{LevelState, Status, Task};

use crate::agent;
use crate::card::told;
use crate::pointed::Pointed;
use crate::strips::paint_mark;
use crate::theme;
use crate::workspace::{Page, Workspace};

/// Room around the panel.
pub const PADDING: f32 = 14.0;
const TAB_HEIGHT: f32 = 34.0;

/// Draws the page that is open.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let line = Stroke::new(1.0, theme::colors(ui.ctx()).line);
    let y = ui.cursor().top() + TAB_HEIGHT - 0.5;
    ui.painter().with_clip_rect(ui.ctx().content_rect()).hline(
        ui.max_rect().expand(PADDING).x_range(),
        y,
        line,
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let waiting = workspace.chat.as_ref().map_or(0, |chat| chat.talk.questions.len());
        let agent = match waiting {
            0 => texts.agent.to_owned(),
            _ => format!("{} ({waiting})", texts.agent),
        };
        tab(workspace, ui, Page::Team, texts.team);
        tab(workspace, ui, Page::Element, texts.element);
        tab(workspace, ui, Page::Agent, &agent);
    });
    ui.add_space(8.0);
    if workspace.page == Page::Agent {
        agent::show(workspace, ui);
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match workspace.page {
        Page::Team => team(workspace, ui),
        Page::Element => element(workspace, ui),
        Page::Agent => {}
    });
}

/// The name of a page, with a line under it when it is open.
fn tab(workspace: &mut Workspace, ui: &mut Ui, page: Page, name: &str) {
    let is_open = workspace.page == page;
    let colors = theme::colors(ui.ctx());
    let ink = if is_open { colors.ink } else { colors.soft_ink };
    let galley = ui.painter().layout_no_wrap(name.to_owned(), theme::plain(theme::TEXT), ink);
    let size = Vec2::new(galley.size().x, TAB_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_open, name));
    let ink = if response.hovered() || response.has_focus() { colors.ink } else { ink };
    let place = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), rect);
    ui.painter().galley_with_override_text_color(place.min, galley, ink);
    if is_open {
        let line = Stroke::new(1.5, colors.gold);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, line);
    }
    if response.clicked() {
        workspace.page = page;
    }
}

fn team(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let plan = &workspace.game.plan;
    let blocks = [
        (texts.working, plan.with_status(Status::Doing).collect::<Vec<_>>()),
        (texts.in_review, plan.with_status(Status::Review).collect()),
        (texts.can_start, plan.ready()),
    ];
    let mut clicked = None;
    for (title, tasks) in blocks {
        ui.label(RichText::new(title).font(theme::strong(theme::TEXT)));
        if tasks.is_empty() {
            ui.label(soft(texts.nothing));
        }
        for task in tasks {
            if entry(workspace, ui, task) {
                clicked = Some(task.id.clone());
            }
        }
        ui.add_space(10.0);
    }
    if let Some(id) = clicked {
        workspace.go_to(&id);
    }
}

fn entry(workspace: &Workspace, ui: &mut Ui, task: &Task) -> bool {
    ui.horizontal(|ui| {
        paint_mark(ui, task.status);
        let name = ui
            .link(RichText::new(workspace.texts.task(&task.id)).color(theme::colors(ui.ctx()).ink));
        ui.label(soft(workspace.texts.role(&task.role)));
        name.on_hover_text(&task.title).clicked()
    })
    .inner
}

fn element(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let Some(task) = workspace.chosen_task() else {
        ui.label(soft(texts.nothing_chosen));
        return;
    };
    ui.label(RichText::new(texts.task(&task.id)).font(theme::strong(14.0)));
    ui.horizontal(|ui| {
        paint_mark(ui, task.status);
        ui.label(texts.status(task.status));
        ui.label(soft(texts.role(&task.role)));
    });
    ui.add_space(6.0);
    ui.label(&task.title);
    if task.attempts > 0 {
        ui.label(soft(&format!("{}: {}", texts.sent_back, task.attempts)));
    }
    if let Some(level) = workspace.verdict(&task.id) {
        let colors = theme::colors(ui.ctx());
        let shown = match level.state {
            LevelState::Passed => Some((texts.bot_finishes, colors.ink)),
            LevelState::Failed => Some((texts.bot_fails, colors.red)),
            LevelState::Unplayed => Some((texts.bot_has_not_played, colors.soft_ink)),
            LevelState::Unknown => None,
        };
        if let Some((text, color)) = shown {
            ui.label(RichText::new(told(text, level)).color(color));
        }
    }
    let needs: Vec<String> = task.depends.iter().map(|id| texts.task(id)).collect();
    list(ui, texts.needs, &needs);
    list(ui, texts.done_when, &task.accept);
    let (id, title) = (task.id.clone(), task.title.clone());
    ui.add_space(10.0);
    if ui.button(texts.ask_about_it).clicked() {
        workspace.point_at(Pointed::Task { id: id.clone(), title });
    }
    if workspace.board_file.place_of(&id).is_some() {
        ui.add_space(10.0);
        if ui.button(texts.place_back).clicked() {
            workspace.edit(Edit::Move { id, to: None });
        }
    }
}

fn list(ui: &mut Ui, title: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    ui.add_space(10.0);
    ui.label(RichText::new(title).font(theme::strong(theme::TEXT)));
    for line in lines {
        ui.label(line);
    }
}

pub fn soft(text: &str) -> RichText {
    RichText::new(text).weak()
}

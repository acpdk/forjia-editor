//! The right panel: what the agents do, or what the chosen task is.

use eframe::egui::{RichText, ScrollArea, Ui};
use forjia_board::Edit;
use forjia_project::{Status, Task};

use crate::strips::paint_mark;
use crate::theme;
use crate::workspace::{Page, Workspace};

/// Draws the page that is open.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut workspace.page, Page::Team, texts.team);
        ui.selectable_value(&mut workspace.page, Page::Element, texts.element);
    });
    ui.separator();
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match workspace.page {
        Page::Team => team(workspace, ui),
        Page::Element => element(workspace, ui),
    });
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
        let name = ui.link(RichText::new(workspace.texts.task(&task.id)).color(theme::INK));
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
    if let Some(run) = workspace.game.runs.get(&task.id) {
        let (text, color) = if run.passed {
            (texts.bot_finishes, theme::INK)
        } else {
            (texts.bot_fails, theme::RED)
        };
        ui.label(
            RichText::new(format!("{text} ({:.1} s). {}", run.seconds, run.reason)).color(color),
        );
    }
    let needs: Vec<String> = task.depends.iter().map(|id| texts.task(id)).collect();
    list(ui, texts.needs, &needs);
    list(ui, texts.done_when, &task.accept);
    let id = task.id.clone();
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

fn soft(text: &str) -> RichText {
    RichText::new(text).color(theme::SOFT_INK)
}

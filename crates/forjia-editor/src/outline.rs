//! Everything on the board as a list, by block, to find a task and go to it.

use eframe::egui::{
    Align2, Color32, Rect, RichText, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo,
};
use forjia_board::CardKind;
use forjia_project::Task;

use crate::card;
use crate::status;
use crate::theme;
use crate::workspace::Workspace;

const ROW_HEIGHT: f32 = 24.0;
const MARGIN: f32 = 12.0;

/// Draws the list. Clicking a row chooses its task and brings its card into view.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let mut clicked = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(8.0);
        for heading in &workspace.layout.headings {
            let tasks: Vec<&Task> = tasks_of(workspace, heading.phase.as_deref()).collect();
            let name = heading
                .phase
                .as_deref()
                .map_or(workspace.texts.levels, |phase| workspace.texts.phase(phase));
            title(workspace, ui, name, &tasks);
            for task in tasks {
                if row(workspace, ui, task) {
                    clicked = Some(task.id.clone());
                }
            }
            ui.add_space(12.0);
        }
    });
    if let Some(id) = clicked {
        workspace.go_to(&id);
    }
}

fn tasks_of<'a>(
    workspace: &'a Workspace,
    phase: Option<&'a str>,
) -> impl Iterator<Item = &'a Task> {
    workspace
        .layout
        .cards
        .iter()
        .filter(move |card| (card.kind == CardKind::Level) == phase.is_none())
        .filter_map(|card| workspace.game.plan.task(&card.id))
        .filter(move |task| phase.is_none_or(|phase| task.phase == phase))
}

fn title(workspace: &Workspace, ui: &mut Ui, name: &str, tasks: &[&Task]) {
    let finished = tasks.iter().filter(|task| task.status.is_finished()).count();
    ui.horizontal(|ui| {
        ui.set_height(ROW_HEIGHT);
        ui.add_space(MARGIN);
        ui.label(RichText::new(name).size(theme::SMALL_TEXT).weak());
        ui.with_layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            ui.add_space(MARGIN);
            let count = RichText::new(workspace.texts.part(finished, tasks.len()));
            ui.label(count.size(theme::SMALL_TEXT).color(theme::colors(ui.ctx()).soft_ink));
        });
    });
}

fn row(workspace: &Workspace, ui: &mut Ui, task: &Task) -> bool {
    let size = Vec2::new(ui.available_width(), ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let is_chosen = workspace.chosen.as_deref() == Some(&task.id);
    let name = workspace.texts.task(&task.id);
    response.widget_info(|| {
        let state = workspace.texts.status(task.status);
        WidgetInfo::selected(Role::Button, true, is_chosen, format!("{name}, {state}"))
    });
    let fill = if is_chosen {
        theme::colors(ui.ctx()).chosen
    } else if response.hovered() || response.has_focus() {
        theme::colors(ui.ctx()).hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect.shrink2(Vec2::new(6.0, 0.0)), 5.0, fill);
    let mark = rect.left_center() + Vec2::new(MARGIN + 8.0, 0.0);
    status::paint(ui.painter(), mark, status::RADIUS, task.status);
    let text = Rect::from_min_max(mark + Vec2::new(12.0, -ROW_HEIGHT / 2.0), rect.right_bottom());
    card::line(
        ui.painter(),
        text,
        Align2::LEFT_CENTER,
        &name,
        (theme::plain(theme::TEXT), theme::colors(ui.ctx()).ink),
    );
    response.clicked()
}

//! The bars around the board: menus, stages, tools and state.

use eframe::egui::{
    Align, Button, Color32, Key, KeyboardShortcut, Layout, MenuBar, Modifiers, Pos2, Response,
    RichText, Role, Sense, Stroke, Ui, Vec2, WidgetInfo,
};
use forjia_project::{StageState, Status};

use crate::editor::Request;
use crate::status;
use crate::theme;
use crate::workspace::{Tool, Workspace};

const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const SHOW_ALL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);
const MARK_WIDTH: f32 = 14.0;

/// Menus and the name of the game.
pub fn menus(workspace: &mut Workspace, ui: &mut Ui) -> Option<Request> {
    let texts = workspace.texts;
    if ui.input_mut(|input| input.consume_shortcut(&UNDO)) {
        workspace.undo();
    }
    if ui.input_mut(|input| input.consume_shortcut(&SHOW_ALL)) {
        workspace.has_to_fit = true;
    }
    let mut request = None;
    MenuBar::new().ui(ui, |ui| {
        ui.menu_button(texts.file, |ui| {
            if ui.button(texts.open_folder).clicked() {
                request = Some(Request::OpenFolder);
            }
            if ui.button(texts.close_game).clicked() {
                request = Some(Request::Close);
            }
        });
        ui.menu_button(texts.edit, |ui| {
            let undo = Button::new(texts.undo).shortcut_text(ui.ctx().format_shortcut(&UNDO));
            if ui.add_enabled(workspace.can_undo(), undo).clicked() {
                workspace.undo();
            }
        });
        ui.menu_button(texts.view, |ui| {
            let all =
                Button::new(texts.show_all).shortcut_text(ui.ctx().format_shortcut(&SHOW_ALL));
            if ui.add(all).clicked() {
                workspace.has_to_fit = true;
            }
            ui.checkbox(&mut workspace.is_team_open, texts.team_panel);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let name = texts.task(&workspace.game.game.name);
            ui.label(RichText::new(name).font(theme::strong(theme::TEXT)))
                .on_hover_text(&workspace.game.game.pitch);
        });
    });
    request
}

/// The stages of the game, and what is missing to pass the current one.
pub fn stages(workspace: &Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    ui.horizontal(|ui| {
        let flow = match &workspace.stages {
            Some(Ok(flow)) => flow,
            Some(Err(error)) => {
                let text = format!("{}: {error}", texts.stages_unknown);
                ui.add(eframe::egui::Label::new(RichText::new(text).color(theme::RED)).truncate());
                return;
            }
            None => {
                ui.spinner();
                return;
            }
        };
        for stage in &flow.stages {
            let is_current = stage.state == StageState::Current;
            let color = if stage.state == StageState::Passed || is_current {
                theme::INK
            } else {
                theme::SOFT_INK
            };
            let mark = match stage.state {
                StageState::Passed => Status::Done,
                StageState::Current => Status::Doing,
                StageState::Failing | StageState::Pending => Status::Todo,
            };
            paint_mark(ui, mark);
            let font =
                if is_current { theme::strong(theme::TEXT) } else { theme::plain(theme::TEXT) };
            let label = ui.label(RichText::new(texts.stage(&stage.id)).font(font).color(color));
            if !stage.problems.is_empty() {
                label.on_hover_text(stage.problems.join("\n"));
            }
            ui.add_space(4.0);
        }
        let current = flow.stages.iter().find(|stage| stage.state == StageState::Current);
        let text = match current.map(|stage| stage.problems.first()) {
            Some(Some(problem)) => format!("{}: {problem}", texts.missing),
            Some(None) => String::new(),
            None => texts.all_stages.to_owned(),
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = RichText::new(text).color(theme::SOFT_INK);
            ui.add(eframe::egui::Label::new(text).truncate());
        });
    });
}

/// Paints the mark of a state in a line of text.
pub fn paint_mark(ui: &mut Ui, mark: Status) {
    let height = ui.text_style_height(&eframe::egui::TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(MARK_WIDTH, height), Sense::hover());
    status::paint(ui.painter(), rect.center(), status::RADIUS, mark);
}

/// The tools of the board, each with its key.
pub fn tools(workspace: &mut Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    for (tool, name, key) in [
        (Tool::Select, texts.select, Key::V),
        (Tool::Hand, texts.hand, Key::H),
        (Tool::Pencil, texts.pencil, Key::P),
    ] {
        let is_on = workspace.tool == tool;
        let has_pressed = !ui.ctx().egui_wants_keyboard_input()
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        let button = tool_button(ui, tool, is_on);
        button.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_on, name));
        if button.on_hover_text(format!("{name} ({})", key.name())).clicked() || has_pressed {
            workspace.tool = tool;
        }
    }
}

fn tool_button(ui: &mut Ui, tool: Tool, is_on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let (fill, ink) = match (is_on, response.hovered() || response.has_focus()) {
        (true, _) => (theme::INK, Color32::WHITE),
        (false, true) => (theme::CHOSEN, theme::INK),
        (false, false) => (Color32::TRANSPARENT, theme::INK),
    };
    ui.painter().rect_filled(rect, 5.0, fill);
    let center = rect.center();
    let line = |points: &[[f32; 2]]| {
        let points: Vec<Pos2> = points.iter().map(|&[x, y]| center + Vec2::new(x, y)).collect();
        ui.painter().line(points, Stroke::new(1.4, ink));
    };
    match tool {
        Tool::Select => line(&[
            [-4.0, -5.5],
            [-4.0, 5.0],
            [-1.2, 2.4],
            [1.0, 6.0],
            [2.8, 5.0],
            [1.0, 1.6],
            [4.6, 1.4],
            [-4.0, -5.5],
        ]),
        Tool::Hand => {
            line(&[[-6.5, 0.0], [6.5, 0.0]]);
            line(&[[0.0, -6.5], [0.0, 6.5]]);
            line(&[[-2.0, -4.5], [0.0, -6.5], [2.0, -4.5]]);
            line(&[[-2.0, 4.5], [0.0, 6.5], [2.0, 4.5]]);
            line(&[[-4.5, -2.0], [-6.5, 0.0], [-4.5, 2.0]]);
            line(&[[4.5, -2.0], [6.5, 0.0], [4.5, 2.0]]);
        }
        Tool::Pencil => {
            line(&[[-5.5, 5.5], [-4.5, 2.0], [3.0, -5.5], [5.5, -3.0], [-2.0, 4.5], [-5.5, 5.5]]);
        }
    }
    response
}

/// Agents at work, tasks finished, problems with files and zoom.
pub fn state(workspace: &Workspace, ui: &mut Ui) {
    let texts = workspace.texts;
    let plan = &workspace.game.plan;
    ui.horizontal(|ui| {
        paint_mark(ui, Status::Doing);
        let working = plan.with_status(Status::Doing).count();
        ui.small(format!("{}: {working}", texts.working));
        ui.add_space(8.0);
        let finished = plan.tasks.iter().filter(|task| task.status.is_finished()).count();
        ui.small(format!("{} {}", texts.part(finished, plan.tasks.len()), texts.accepted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.small(format!("{:.0} %", workspace.camera.zoom() * 100.0));
            let problems = workspace.board_problem.iter().chain(&workspace.game.problems);
            for problem in problems {
                let text = RichText::new(problem).size(theme::SMALL_TEXT).color(theme::RED);
                ui.add(eframe::egui::Label::new(text).truncate()).on_hover_text(problem);
            }
        });
    });
}

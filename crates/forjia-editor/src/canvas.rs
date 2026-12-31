//! The board itself: it draws what is in view and turns the pointer into changes.

use eframe::egui::{
    self, CursorIcon, Id, Key, Painter, PointerButton, Pos2, Rect, Response, Role, Sense, Ui, Vec2,
    WidgetInfo,
};
use forjia_board::{Card, Edit, MAX_POINTS, Stroke};

use crate::card;
use crate::theme;
use crate::workspace::{Tool, Workspace};

const GRID_STEP: f32 = 20.0;
/// Closer dots on the screen than this look like a grey sheet.
const CLOSEST_DOTS: f32 = 12.0;
/// Room around a card for its captions and its selection.
const AROUND_CARD: f32 = 32.0;
/// Shortest move of the pencil on the screen that adds a point.
const PENCIL_STEP: f32 = 2.0;

/// Draws the board and answers to the pointer.
pub fn show(workspace: &mut Workspace, ui: &mut Ui) {
    let (screen, background) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if workspace.has_to_fit && !workspace.layout.cards.is_empty() {
        workspace.camera.fit_width(workspace.layout.bounds(), screen);
        workspace.has_to_fit = false;
    }
    let painter = ui.painter_at(screen);
    move_camera(workspace, ui, &background);
    paint_grid(workspace, &painter, screen);
    if workspace.game.plan.tasks.is_empty() {
        let ink = (theme::plain(theme::TEXT), theme::colors(painter.ctx()).soft_ink);
        card::line(&painter, screen, egui::Align2::CENTER_CENTER, workspace.texts.no_plan, ink);
    }
    paint_headings(workspace, &painter);
    let cards = workspace.layout.cards.clone();
    for card in &cards {
        show_card(workspace, ui, &painter, card, screen);
    }
    paint_strokes(workspace, &painter);
    draw(workspace, ui, &background);
    if background.clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
        workspace.chosen = None;
    }
    if background.hovered() {
        ui.set_cursor_icon(match workspace.tool {
            Tool::Select => CursorIcon::Default,
            Tool::Hand => CursorIcon::Grab,
            Tool::Pencil => CursorIcon::Crosshair,
        });
    }
}

fn move_camera(workspace: &mut Workspace, ui: &Ui, background: &Response) {
    if let Some(id) = workspace.destination.take()
        && let Some(card) = workspace.layout.cards.iter().find(|card| card.id == id)
    {
        let now = workspace.camera.to_screen(card.rect.center());
        workspace.camera.pan(background.rect.center() - now);
    }
    // What is over the board, such as a menu, keeps the wheel for itself.
    if ui.rect_contains_pointer(background.rect) {
        let (scroll, zoom, pointer) = ui.input(|input| {
            (input.smooth_scroll_delta(), input.zoom_delta(), input.pointer.hover_pos())
        });
        if let Some(pointer) = pointer {
            workspace.camera.zoom_around(pointer, zoom);
        }
        workspace.camera.pan(scroll);
    }
    let is_free = workspace.tool != Tool::Pencil && background.dragged_by(PointerButton::Primary);
    if is_free || background.dragged_by(PointerButton::Middle) {
        workspace.camera.pan(background.drag_delta());
    }
}

fn paint_grid(workspace: &Workspace, painter: &Painter, screen: Rect) {
    let mut step = GRID_STEP * workspace.camera.zoom();
    while step < CLOSEST_DOTS {
        step *= 2.0;
    }
    let origin = workspace.camera.to_screen(Pos2::ZERO);
    let first = |start: f32, origin: f32| start + (origin - start).rem_euclid(step);
    let mut y = first(screen.top(), origin.y);
    while y < screen.bottom() {
        let mut x = first(screen.left(), origin.x);
        while x < screen.right() {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(x, y), Vec2::splat(1.5)),
                0.0,
                theme::colors(painter.ctx()).grid,
            );
            x += step;
        }
        y += step;
    }
}

fn paint_headings(workspace: &Workspace, painter: &Painter) {
    let texts = workspace.texts;
    for heading in &workspace.layout.headings {
        let name = heading.phase.as_deref().map_or(texts.levels, |phase| texts.phase(phase));
        let place = Rect::from_min_size(heading.place, Vec2::new(860.0, 20.0));
        let font = theme::strong(14.0 * workspace.camera.zoom());
        let place = workspace.camera.rect_to_screen(place);
        card::line(
            painter,
            place,
            egui::Align2::LEFT_CENTER,
            name,
            (font, theme::colors(painter.ctx()).ink),
        );
    }
}

fn show_card(workspace: &mut Workspace, ui: &Ui, painter: &Painter, card: &Card, screen: Rect) {
    let is_moving = |(id, _): &&(String, Pos2)| *id == card.id;
    let place = workspace.moving.as_ref().filter(is_moving).map_or(card.rect.min, |(_, now)| *now);
    let rect = Rect::from_min_size(place, card.rect.size());
    let shown = workspace.camera.rect_to_screen(rect);
    let around = AROUND_CARD * workspace.camera.zoom().max(1.0);
    if !shown.expand(around).intersects(screen) {
        return;
    }
    if workspace.tool == Tool::Select {
        let id = Id::unique(("card", &card.id));
        let response = ui.interact(shown.intersect(screen), id, Sense::click_and_drag());
        answer(workspace, card, place, &response);
    }
    if let Some(task) = workspace.game.plan.task(&card.id) {
        card::paint(workspace, painter, task, card.kind, shown);
    }
}

fn answer(workspace: &mut Workspace, card: &Card, place: Pos2, response: &Response) {
    response.widget_info(|| {
        let status = workspace.game.plan.task(&card.id).map(|task| task.status).unwrap_or_default();
        let texts = workspace.texts;
        let name = format!("{}, {}", texts.task(&card.id), texts.status(status));
        WidgetInfo::labeled(Role::Button, true, name)
    });
    if response.clicked() || response.drag_started_by(PointerButton::Primary) {
        workspace.choose(&card.id);
    }
    if response.dragged_by(PointerButton::Middle) {
        workspace.camera.pan(response.drag_delta());
    }
    if response.dragged_by(PointerButton::Primary) {
        let now = place + response.drag_delta() / workspace.camera.zoom();
        workspace.moving = Some((card.id.clone(), now));
    }
    if response.drag_stopped()
        && let Some((id, now)) = workspace.moving.take()
    {
        workspace.edit(Edit::Move { id, to: Some(now) });
    }
}

fn paint_strokes(workspace: &Workspace, painter: &Painter) {
    let line = egui::Stroke::new(
        1.8 * workspace.camera.zoom().max(0.4),
        theme::colors(painter.ctx()).soft_ink,
    );
    let now = workspace.drawing.iter();
    for stroke in workspace.board_file.strokes().iter().chain(now) {
        let points: Vec<Pos2> = stroke
            .points
            .iter()
            .map(|&[x, y]| workspace.camera.to_screen(Pos2::new(x, y)))
            .collect();
        if Rect::from_points(&points).expand(line.width).intersects(painter.clip_rect()) {
            painter.line(points, line);
        }
    }
}

fn draw(workspace: &mut Workspace, ui: &Ui, background: &Response) {
    if workspace.tool == Tool::Pencil && background.dragged_by(PointerButton::Primary) {
        // The first frame of a drag comes a little after the press, so it starts where that was.
        let start = background
            .drag_started()
            .then(|| ui.input(|input| input.pointer.press_origin()))
            .flatten();
        let points = start.into_iter().chain(background.interact_pointer_pos());
        let shortest = PENCIL_STEP / workspace.camera.zoom();
        for point in points.map(|point| workspace.camera.to_board(point)) {
            let stroke = workspace.drawing.get_or_insert_default();
            let is_first = stroke.points.is_empty();
            let last = stroke.points.last().map_or(point, |&[x, y]| Pos2::new(x, y));
            if is_first || last.distance(point) >= shortest {
                stroke.points.push([point.x, point.y]);
            }
        }
    }
    let is_full = |stroke: &Stroke| stroke.points.len() >= MAX_POINTS;
    let is_over = background.drag_stopped() || workspace.drawing.as_ref().is_some_and(is_full);
    if is_over && let Some(stroke) = workspace.drawing.take() {
        workspace.edit(Edit::Draw(stroke));
    }
}

//! One task on the board. What is not built yet looks drawn by hand; what exists has clean edges.

use eframe::egui::epaint::RectShape;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind, TextureHandle, Vec2,
    pos2,
};
use forjia_board::{CardKind, hand_drawn_box, seed_of};
use forjia_project::{LevelState, Status, Task, Verdict};

use crate::status;
use crate::texts::Texts;
use crate::theme;
use crate::workspace::Workspace;

/// Text smaller than this on the screen is a smudge that costs time to draw.
const SMALLEST_TEXT: f32 = 4.0;
const CAPTION_ROOM: f32 = 24.0;
const PADDING: f32 = 10.0;

/// Paints a task in its rectangle of the screen.
pub fn paint(workspace: &Workspace, painter: &Painter, task: &Task, kind: CardKind, rect: Rect) {
    let zoom = workspace.camera.zoom();
    match kind {
        CardKind::Level => paint_level(workspace, painter, task, rect, zoom),
        CardKind::Task => paint_task(workspace, painter, task, rect, zoom),
    }
    if workspace.chosen.as_deref() == Some(&task.id) {
        let line = Stroke::new(1.5, theme::colors(painter.ctx()).ink);
        painter.rect_stroke(rect.expand(3.0), theme::CORNER + 3, line, StrokeKind::Outside);
    }
}

fn paint_level(workspace: &Workspace, painter: &Painter, task: &Task, rect: Rect, zoom: f32) {
    let texts = workspace.texts;
    let level = workspace.game.levels.iter().find(|level| level.id == task.id);
    let picture = workspace.pictures.get(&task.id);
    paint_box(painter, task, rect, status::color(theme::colors(painter.ctx()), task.status));
    if let Some(picture) = picture {
        paint_picture(painter, picture, rect.shrink(zoom));
    }
    let above = Rect::from_min_size(
        rect.min - Vec2::new(0.0, CAPTION_ROOM * zoom),
        Vec2::new(rect.width(), CAPTION_ROOM * zoom),
    );
    let name = texts.task(&task.id);
    let purpose = level.map_or("", |level| texts.purpose(&level.purpose));
    let used = line(
        painter,
        above,
        Align2::LEFT_CENTER,
        &name,
        (name_font(task, 12.0 * zoom), theme::colors(painter.ctx()).ink),
    );
    let rest = above.with_min_x(used.right() + 8.0 * zoom);
    line(
        painter,
        rest,
        Align2::LEFT_CENTER,
        purpose,
        (body_font(task, 12.0 * zoom), theme::colors(painter.ctx()).soft_ink),
    );
    if let (None, Some(level)) = (picture, level) {
        let inside = rect.shrink(PADDING * zoom);
        paragraph(
            painter,
            inside,
            &level.remember,
            (body_font(task, 13.0 * zoom), theme::colors(painter.ctx()).soft_ink),
        );
    }
    let below = Rect::from_min_size(rect.left_bottom(), above.size());
    paint_state(workspace, painter, task, below, zoom);
}

/// Under a level: what ForjIA says that the bot proved in it, or else where the task stands.
fn paint_state(workspace: &Workspace, painter: &Painter, task: &Task, rect: Rect, zoom: f32) {
    let texts = workspace.texts;
    let (mark, text) = level_state(workspace.verdict(&task.id), task.status, texts);
    let radius = status::RADIUS * zoom;
    let center = rect.left_center() + Vec2::new(radius, 0.0);
    status::paint(painter, center, radius, mark);
    let rest = rect.with_min_x(center.x + radius + 6.0 * zoom);
    line(
        painter,
        rest,
        Align2::LEFT_CENTER,
        &text,
        (theme::plain(11.0 * zoom), status::text_color(theme::colors(painter.ctx()), mark)),
    );
}

/// The mark and the words of a level. One that is being changed is not finished, whatever the bot did.
pub fn level_state(level: Option<&Verdict>, task: Status, texts: &Texts) -> (Status, String) {
    match level {
        Some(level) if level.state == LevelState::Failed => {
            (Status::Failed, told(texts.bot_fails, level))
        }
        Some(level) if level.state == LevelState::Passed && task == Status::Done => {
            (Status::Done, told(texts.bot_finishes, level))
        }
        _ => (task, texts.status(task).to_owned()),
    }
}

/// A verdict with its time and its reason, when it has them.
pub fn told(what: &str, level: &Verdict) -> String {
    let seconds = level.seconds.map(|seconds| format!(" ({seconds:.1} s)")).unwrap_or_default();
    let reason = if level.reason.is_empty() { "" } else { ": " };
    format!("{what}{seconds}{reason}{}", level.reason)
}

fn paint_task(workspace: &Workspace, painter: &Painter, task: &Task, rect: Rect, zoom: f32) {
    let texts = workspace.texts;
    // Finished tasks are most of the board, so they step back and the rest stands out.
    let color = if task.status.is_finished() {
        theme::colors(painter.ctx()).edge
    } else {
        status::color(theme::colors(painter.ctx()), task.status)
    };
    paint_box(painter, task, rect, color);
    let inside = rect.shrink(PADDING * zoom);
    let radius = status::RADIUS * zoom;
    let top = Rect::from_min_size(inside.min, Vec2::new(inside.width(), 16.0 * zoom));
    let center = top.left_center() + Vec2::new(radius, 0.0);
    status::paint(painter, center, radius, task.status);
    let name = top.with_min_x(center.x + radius + 6.0 * zoom);
    let ink = (name_font(task, 12.0 * zoom), theme::colors(painter.ctx()).ink);
    line(painter, name, Align2::LEFT_CENTER, &texts.task(&task.id), ink);
    let bottom = Rect::from_min_max(pos2(name.left(), inside.bottom() - 16.0 * zoom), inside.max);
    let text = format!("{}. {}", texts.role(&task.role), texts.status(task.status));
    let soft = (theme::plain(11.0 * zoom), theme::colors(painter.ctx()).soft_ink);
    line(painter, bottom, Align2::LEFT_CENTER, &text, soft);
}

fn paint_box(painter: &Painter, task: &Task, rect: Rect, color: Color32) {
    painter.rect_filled(rect, theme::CORNER, theme::colors(painter.ctx()).surface);
    if task.status != Status::Todo {
        let line = Stroke::new(1.0, color);
        painter.rect_stroke(rect, CornerRadius::same(theme::CORNER), line, StrokeKind::Inside);
        return;
    }
    for side in hand_drawn_box(rect, seed_of(&task.id)) {
        painter.line(side, Stroke::new(1.2, color));
    }
}

/// Fills the rectangle with the middle of the picture, without stretching it.
fn paint_picture(painter: &Painter, texture: &TextureHandle, rect: Rect) {
    let size = texture.resolution_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let shown = rect.size() / (size * scale);
    let part = Rect::from_center_size(pos2(0.5, 0.5), shown);
    let picture = RectShape::filled(rect, theme::CORNER - 1, Color32::WHITE);
    painter.add(picture.with_texture(texture.id(), part));
}

fn name_font(task: &Task, size: f32) -> FontId {
    if task.status == Status::Todo { theme::hand(size) } else { theme::strong(size) }
}

fn body_font(task: &Task, size: f32) -> FontId {
    if task.status == Status::Todo { theme::hand(size) } else { theme::plain(size) }
}

/// One line of text, cut with an ellipsis where the rectangle ends. Returns where it is.
pub fn line(
    painter: &Painter,
    rect: Rect,
    align: Align2,
    text: &str,
    (font, color): (FontId, Color32),
) -> Rect {
    if font.size < SMALLEST_TEXT || text.is_empty() || rect.width() <= 0.0 {
        return Rect::from_min_size(rect.min, Vec2::ZERO);
    }
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(rect.width());
    let galley = painter.layout_job(job);
    let place = align.align_size_within_rect(galley.size(), rect);
    painter.galley(place.min, galley, color);
    place
}

fn paragraph(painter: &Painter, rect: Rect, text: &str, (font, color): (FontId, Color32)) {
    if font.size < SMALLEST_TEXT || rect.width() <= 0.0 {
        return;
    }
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping { max_width: rect.width(), max_rows: 5, ..TextWrapping::default() };
    painter.galley(rect.min, painter.layout_job(job), color);
}

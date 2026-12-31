//! The mark of each state. Its shape changes too, so it does not depend on seeing the colours.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};
use forjia_project::Status;

use crate::theme::{self, Colors};

/// Radius of a mark next to the text of the window.
pub const RADIUS: f32 = 3.5;
const DASHES: u8 = 6;

/// Colour of what is in this state.
pub fn color(colors: &Colors, status: Status) -> Color32 {
    match status {
        Status::Done => colors.ink,
        Status::Doing => colors.gold_mark,
        Status::Review => colors.blue,
        Status::Failed => colors.red,
        Status::Todo | Status::Skipped | Status::Handoff | Status::Unknown => colors.soft_ink,
    }
}

/// The same colour where it has to be read as text.
pub fn text_color(colors: &Colors, status: Status) -> Color32 {
    if status == Status::Doing { colors.gold_text } else { color(colors, status) }
}

/// Paints the mark: full when done or working, a ring in review, a square when it failed, a ring
/// of dashes before it starts and a bar when nobody will do it.
pub fn paint(painter: &Painter, center: Pos2, radius: f32, status: Status) {
    let color = color(theme::colors(painter.ctx()), status);
    let line = Stroke::new(radius * 0.45, color);
    match status {
        Status::Done | Status::Doing => {
            painter.circle_filled(center, radius, color);
        }
        Status::Review => {
            painter.circle_stroke(center, radius * 0.85, line);
        }
        Status::Failed => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(radius * 2.0)),
                0.0,
                color,
            );
        }
        Status::Todo => {
            for dash in 0..DASHES {
                let turn = |part: f32| {
                    (f32::from(dash) + part) / f32::from(DASHES) * std::f32::consts::TAU
                };
                let at = |part: f32| center + Vec2::angled(turn(part)) * radius;
                painter.line_segment([at(0.0), at(0.5)], Stroke::new(radius * 0.3, color));
            }
        }
        Status::Skipped | Status::Handoff | Status::Unknown => {
            let half = Vec2::new(radius, 0.0);
            painter.line_segment([center - half, center + half], line);
        }
    }
}

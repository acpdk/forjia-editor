//! What part of the endless board the window shows.

use emath::{Pos2, Rect, Vec2};

const SMALLEST_ZOOM: f32 = 0.1;
const LARGEST_ZOOM: f32 = 8.0;
const FIT_MARGIN: f32 = 24.0;

/// Changes places of the board into places of the screen and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where the origin of the board is on the screen.
    offset: Vec2,
    zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { offset: Vec2::ZERO, zoom: 1.0 }
    }
}

impl Camera {
    /// Points of the screen for each unit of the board.
    #[must_use]
    pub fn zoom(self) -> f32 {
        self.zoom
    }

    /// A place of the board on the screen.
    #[must_use]
    pub fn to_screen(self, place: Pos2) -> Pos2 {
        (place.to_vec2() * self.zoom + self.offset).to_pos2()
    }

    /// A rectangle of the board on the screen.
    #[must_use]
    pub fn rect_to_screen(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect.min), self.to_screen(rect.max))
    }

    /// The place of the board under a point of the screen.
    #[must_use]
    pub fn to_board(self, point: Pos2) -> Pos2 {
        ((point.to_vec2() - self.offset) / self.zoom).to_pos2()
    }

    /// Moves the board with the hand, by a distance on the screen.
    pub fn pan(&mut self, distance: Vec2) {
        self.offset += distance;
    }

    /// Zooms by a factor and keeps what is under `point` where it is.
    pub fn zoom_around(&mut self, point: Pos2, factor: f32) {
        let fixed = self.to_board(point);
        let zoom = (self.zoom * factor).clamp(SMALLEST_ZOOM, LARGEST_ZOOM);
        if zoom.is_finite() {
            self.zoom = zoom;
            self.offset += point - self.to_screen(fixed);
        }
    }

    /// Shows the whole width of `content` from its top, never larger than its real size.
    pub fn fit_width(&mut self, content: Rect, screen: Rect) {
        let room = screen.shrink(FIT_MARGIN);
        if !content.is_positive() || !room.is_positive() {
            return;
        }
        self.zoom = (room.width() / content.width()).clamp(SMALLEST_ZOOM, 1.0);
        let left = room.center().x - content.width() * self.zoom / 2.0;
        self.offset = Vec2::new(left, room.top()) - content.min.to_vec2() * self.zoom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_near(one: Pos2, other: Pos2) -> bool {
        one.distance(other) < 0.01
    }

    #[test]
    fn a_place_goes_to_the_screen_and_back() {
        let mut camera = Camera::default();
        camera.pan(Vec2::new(30.0, -7.0));
        camera.zoom_around(Pos2::new(100.0, 50.0), 1.7);
        let place = Pos2::new(-12.0, 340.0);
        assert!(is_near(camera.to_board(camera.to_screen(place)), place));
        assert_eq!(camera.zoom(), 1.7);
        camera.pan(Vec2::new(3.0, 4.0));
        assert!(is_near(camera.to_board(Pos2::new(103.0, 54.0)), Pos2::new(70.0, 57.0)));
    }

    #[test]
    fn zoom_keeps_what_is_under_the_pointer_even_at_its_limits() {
        let mut camera = Camera::default();
        let pointer = Pos2::new(320.0, 200.0);
        let under = camera.to_board(pointer);
        for factor in [1.3, 100.0, 1e-9, f32::INFINITY, f32::NAN, 0.5] {
            camera.zoom_around(pointer, factor);
            assert!(is_near(camera.to_board(pointer), under), "{factor}");
            assert!((SMALLEST_ZOOM..=LARGEST_ZOOM).contains(&camera.zoom()), "{factor}");
        }
    }

    #[test]
    fn fits_the_width_and_never_enlarges() {
        let screen = Rect::from_min_size(Pos2::new(200.0, 40.0), Vec2::new(800.0, 600.0));
        let mut camera = Camera::default();
        let wide = Rect::from_min_size(Pos2::new(500.0, -300.0), Vec2::new(4_000.0, 9_000.0));
        camera.fit_width(wide, screen);
        let shown = camera.rect_to_screen(wide);
        assert!(is_near(shown.left_top(), Pos2::new(224.0, 64.0)), "{shown:?}");
        assert!((shown.right() - 976.0).abs() < 0.01, "{shown:?}");
        camera.fit_width(Rect::from_min_size(Pos2::ZERO, Vec2::splat(10.0)), screen);
        assert_eq!(camera.zoom(), 1.0);
        let before = camera;
        camera.fit_width(Rect::NOTHING, screen);
        camera.fit_width(wide, Rect::NOTHING);
        assert_eq!(camera, before);
    }
}

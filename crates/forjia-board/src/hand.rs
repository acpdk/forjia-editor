//! Lines that look drawn by hand: what is not built yet is drawn with them.
//!
//! The same seed always gives the same line, so nothing trembles between two pictures.

use emath::{Pos2, Rect, Vec2};

/// Points of each line; enough for its bend to look smooth at the size of a card.
const POINTS: usize = 8;
const MOST_BEND: f32 = 1.6;
const MOST_MISS: f32 = 1.4;

/// A seed for the lines of something, from its id. FNV-1a, 32 bits.
#[must_use]
pub fn seed_of(id: &str) -> u32 {
    id.bytes().fold(0x811c_9dc5, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// The four sides of a box, each a line of its own.
#[must_use]
pub fn hand_drawn_box(rect: Rect, seed: u32) -> [Vec<Pos2>; 4] {
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    let [one, two, three, four] = corners;
    [(one, two, 1), (two, three, 2), (three, four, 3), (four, one, 4)]
        .map(|(from, to, side)| hand_drawn_line(from, to, seed.wrapping_add(side)))
}

/// One line that bends a little and does not quite reach its ends.
#[must_use]
pub fn hand_drawn_line(from: Pos2, to: Pos2, seed: u32) -> Vec<Pos2> {
    let mut chance = Chance(seed);
    let from = from + chance.miss();
    let to = to + chance.miss();
    let across = (to - from).normalized().rot90() * chance.next() * MOST_BEND;
    (0..=POINTS)
        .map(|step| {
            #[expect(clippy::cast_precision_loss, reason = "a handful of points")]
            let along = step as f32 / POINTS as f32;
            from + (to - from) * along + across * 4.0 * along * (1.0 - along)
        })
        .collect()
}

/// Numbers that look random, from -1 to 1. SplitMix32: good enough for a wobble.
struct Chance(u32);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mixed = (self.0 ^ (self.0 >> 16)).wrapping_mul(0x21f0_aaad);
        let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x735a_2d97);
        #[expect(clippy::cast_precision_loss, reason = "a wobble needs no exact number")]
        let share = (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32;
        share * 2.0 - 1.0
    }

    fn miss(&mut self) -> Vec2 {
        Vec2::new(self.next(), self.next()) * MOST_MISS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_thing_is_always_drawn_the_same_and_another_is_not() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0));
        let drawn = |id: &str| hand_drawn_box(rect, seed_of(id));
        assert_eq!(drawn("level-04"), drawn("level-04"));
        assert_ne!(drawn("level-04"), drawn("level-05"));
    }

    /// Worked out apart from this code, so a drawing stays as it is between two versions.
    #[test]
    fn a_line_does_not_change_with_the_editor() {
        assert!((Chance(7).next() - 0.787391).abs() < 0.000_002);
        let line = hand_drawn_line(Pos2::ZERO, Pos2::new(300.0, 0.0), 7);
        assert_eq!(line.len(), POINTS + 1);
        for (index, x, y) in [(0, 1.1023, 1.3451), (2, 75.6090, 1.2145), (8, 299.1225, -0.3255)] {
            assert!(line[index].distance(Pos2::new(x, y)) < 0.001, "{index}: {:?}", line[index]);
        }
    }

    #[test]
    fn a_line_stays_close_to_the_straight_one() {
        for seed in 0..500 {
            for point in hand_drawn_line(Pos2::ZERO, Pos2::new(300.0, 0.0), seed) {
                assert!(point.y.abs() <= MOST_BEND + MOST_MISS + 0.01, "{seed}: {point:?}");
            }
        }
        let nowhere = hand_drawn_line(Pos2::ZERO, Pos2::ZERO, 7);
        assert!(nowhere.iter().all(|point| point.is_finite()));
    }
}

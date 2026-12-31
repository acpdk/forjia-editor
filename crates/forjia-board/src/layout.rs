//! Where each task goes on the board before the person moves it: levels first and large, then one
//! block for each phase of the plan.

use emath::{Pos2, Rect, Vec2};
use forjia_project::{Snapshot, Task};

use crate::file::BoardFile;

const COLUMNS: usize = 3;
const COLUMN_WIDTH: f32 = 272.0;
const COLUMN_GAP: f32 = 22.0;
const LEVEL_HEIGHT: f32 = 153.0;
/// Room under and over a level for its name and its state.
const LEVEL_CAPTIONS: f32 = 56.0;
const TASK_HEIGHT: f32 = 62.0;
const TASK_GAP: f32 = 12.0;
const HEADING_HEIGHT: f32 = 26.0;
const BLOCK_GAP: f32 = 14.0;
/// How ForjIA names the tasks that build a level before the progression exists.
const LEVEL_PREFIX: &str = "level-";

/// How much a card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// A level, with its picture.
    Level,
    /// Any other task: its name and who does it.
    Task,
}

/// One task on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Id of the task.
    pub id: String,
    /// How it is shown.
    pub kind: CardKind,
    /// Where it is on the board.
    pub rect: Rect,
}

/// The title of a block.
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    /// Phase of the block, or `None` for the levels.
    pub phase: Option<String>,
    /// Left and top of the title.
    pub place: Pos2,
}

/// Everything on the board that comes from the plan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Title of each block.
    pub headings: Vec<Heading>,
    /// Every task, in the order they are drawn.
    pub cards: Vec<Card>,
}

impl Layout {
    /// Lays out the tasks of a game and then applies where the person left each one.
    #[must_use]
    pub fn new(game: &Snapshot, file: &BoardFile) -> Self {
        let mut layout = Self::default();
        let mut top = 0.0;
        let levels: Vec<&Task> = levels_in_order(game);
        top = layout.add_block(None, &levels, top);
        for phase in game.plan.used_phases() {
            let tasks: Vec<&Task> = game
                .plan
                .tasks
                .iter()
                .filter(|task| task.phase == phase && !is_level(game, &task.id))
                .collect();
            top = layout.add_block(Some(phase), &tasks, top);
        }
        for card in &mut layout.cards {
            if let Some(place) = file.place_of(&card.id) {
                card.rect = Rect::from_min_size(place, card.rect.size());
            }
        }
        layout
    }

    /// The smallest rectangle with every card in it, or an empty one without cards.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        let cards = self.cards.iter().map(|card| card.rect);
        let titles =
            self.headings.iter().map(|heading| Rect::from_min_max(heading.place, heading.place));
        cards.chain(titles).fold(Rect::NOTHING, Rect::union)
    }

    fn add_block(&mut self, phase: Option<&str>, tasks: &[&Task], top: f32) -> f32 {
        if tasks.is_empty() {
            return top;
        }
        let (kind, size, row_gap) = match phase {
            None => (CardKind::Level, LEVEL_HEIGHT, LEVEL_CAPTIONS),
            Some(_) => (CardKind::Task, TASK_HEIGHT, TASK_GAP),
        };
        self.headings.push(Heading { phase: phase.map(str::to_owned), place: Pos2::new(0.0, top) });
        let mut row_top = top + HEADING_HEIGHT;
        if kind == CardKind::Level {
            row_top += LEVEL_CAPTIONS / 2.0;
        }
        for row in tasks.chunks(COLUMNS) {
            let mut left = 0.0;
            for task in row {
                let rect =
                    Rect::from_min_size(Pos2::new(left, row_top), Vec2::new(COLUMN_WIDTH, size));
                self.cards.push(Card { id: task.id.clone(), kind, rect });
                left += COLUMN_WIDTH + COLUMN_GAP;
            }
            row_top += size + row_gap;
        }
        row_top + BLOCK_GAP
    }
}

fn is_level(game: &Snapshot, id: &str) -> bool {
    if game.levels.is_empty() {
        let number = id.strip_prefix(LEVEL_PREFIX).unwrap_or_default();
        return !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit());
    }
    game.levels.iter().any(|level| level.id == id)
}

fn levels_in_order(game: &Snapshot) -> Vec<&Task> {
    if game.levels.is_empty() {
        return game.plan.tasks.iter().filter(|task| is_level(game, &task.id)).collect();
    }
    let mut found: Vec<&Task> = Vec::new();
    for level in &game.levels {
        if let Some(task) = game.plan.task(&level.id)
            && !found.iter().any(|known| known.id == task.id)
        {
            found.push(task);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::Edit;

    fn game(tasks: &[(&str, &str)], levels: &[&str]) -> Snapshot {
        let tasks: Vec<String> = tasks
            .iter()
            .map(|(id, phase)| format!(r#"{{"id": "{id}", "phase": "{phase}"}}"#))
            .collect();
        let plan = format!(r#"{{"tasks": [{}]}}"#, tasks.join(","));
        let levels: Vec<String> = levels.iter().map(|id| format!(r#"{{"id": "{id}"}}"#)).collect();
        Snapshot {
            plan: serde_json::from_str(&plan).unwrap(),
            levels: serde_json::from_str(&format!("[{}]", levels.join(","))).unwrap(),
            ..Snapshot::default()
        }
    }

    fn ids(layout: &Layout, kind: CardKind) -> Vec<&str> {
        layout.cards.iter().filter(|card| card.kind == kind).map(|card| card.id.as_str()).collect()
    }

    #[test]
    fn every_task_is_there_once_and_none_covers_another() {
        let tasks: Vec<(String, &str)> = (0..40)
            .map(|index| (format!("task-{index}"), ["design", "production", "release"][index % 3]))
            .chain((1..8).map(|index| (format!("level-0{index}"), "production")))
            .collect();
        let named: Vec<(&str, &str)> =
            tasks.iter().map(|(id, phase)| (id.as_str(), *phase)).collect();
        let layout = Layout::new(&game(&named, &[]), &BoardFile::default());
        assert_eq!(layout.cards.len(), tasks.len());
        assert_eq!(ids(&layout, CardKind::Level).len(), 7);
        for (index, card) in layout.cards.iter().enumerate() {
            for other in &layout.cards[index + 1..] {
                assert!(!card.rect.intersects(other.rect), "{} covers {}", card.id, other.id);
            }
            for heading in &layout.headings {
                assert!(!card.rect.contains(heading.place), "{} covers a title", card.id);
            }
        }
        assert!(layout.cards.iter().all(|card| layout.bounds().contains_rect(card.rect)));
    }

    #[test]
    fn levels_go_first_and_each_phase_starts_under_the_one_before() {
        let tasks = [("level-01", "p"), ("a", "p"), ("b", "p"), ("c", "p"), ("d", "p"), ("e", "q")];
        let layout = Layout::new(&game(&tasks, &[]), &BoardFile::default());
        let titles: Vec<f32> = layout.headings.iter().map(|heading| heading.place.y).collect();
        assert_eq!(titles, [0.0, 277.0, 465.0]);
        let places: Vec<(f32, f32)> =
            layout.cards.iter().map(|card| (card.rect.left(), card.rect.top())).collect();
        let row = [(0.0, 303.0), (294.0, 303.0), (588.0, 303.0)];
        assert_eq!(places, [&[(0.0, 54.0)], &row[..], &[(0.0, 377.0), (0.0, 491.0)]].concat());
    }

    #[test]
    fn levels_go_in_the_order_they_are_played() {
        let tasks = [("level-01", "p"), ("cave", "p"), ("forest", "p")];
        let layout = Layout::new(
            &game(&tasks, &["forest", "cave", "forest", "gone"]),
            &BoardFile::default(),
        );
        assert_eq!(ids(&layout, CardKind::Level), ["forest", "cave"]);
        assert_eq!(ids(&layout, CardKind::Task), ["level-01"]);
    }

    #[test]
    fn a_card_stays_where_the_person_left_it() {
        let mut file = BoardFile::default();
        file.apply(Edit::Move { id: "a".into(), to: Some(Pos2::new(-300.0, 900.0)) }).unwrap();
        let layout = Layout::new(&game(&[("a", "p"), ("b", "p")], &[]), &file);
        assert_eq!(layout.cards[0].rect.min, Pos2::new(-300.0, 900.0));
        assert_eq!(layout.cards[1].rect.min.x, COLUMN_WIDTH + COLUMN_GAP);
        assert!(layout.bounds().contains(Pos2::new(-300.0, 900.0)));
    }

    #[test]
    fn a_game_without_tasks_is_an_empty_board() {
        let layout = Layout::new(&Snapshot::default(), &BoardFile::default());
        assert_eq!(layout, Layout::default());
        assert!(!layout.bounds().is_positive());
    }
}

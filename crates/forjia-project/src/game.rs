//! `game.yaml` and the levels of `docs/levels/progression.json`.

use serde::Deserialize;

/// The part of `game.yaml` that the editor shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// Name of the game, in lowercase with hyphens.
    pub name: String,
    /// The game in one sentence.
    pub pitch: String,
    /// Engine that the game is made with; `forjia` is ForjIA Engine.
    pub engine: String,
}

#[derive(Deserialize)]
struct GameFile {
    #[serde(default)]
    game: GameSection,
    #[serde(default)]
    engine: EngineSection,
}

#[derive(Default, Deserialize)]
struct GameSection {
    #[serde(default)]
    name: String,
    #[serde(default)]
    pitch: String,
}

#[derive(Default, Deserialize)]
struct EngineSection {
    #[serde(default)]
    name: String,
}

impl Game {
    pub(crate) fn from_yaml(text: &str) -> Result<Self, String> {
        let file: GameFile = serde_saphyr::from_str(text).map_err(|error| error.to_string())?;
        Ok(Self { name: file.game.name, pitch: file.game.pitch, engine: file.engine.name })
    }
}

/// One level, in the order the player meets them.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Level {
    /// The same id as the task that builds the level.
    pub id: String,
    /// What the level is for: `teach`, `develop`, `twist`, `test`, `rest` or `story`.
    #[serde(default)]
    pub purpose: String,
    /// The one thing the player takes away.
    #[serde(default)]
    pub remember: String,
    /// Planned difficulty, from 0 to 1.
    #[serde(default)]
    pub intensity: Option<f32>,
}

#[derive(Deserialize)]
pub(crate) struct Progression {
    pub(crate) levels: Vec<Level>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_editor_shows_and_ignores_the_rest() {
        let text =
            "game:\n  name: moss\n  pitch: A small plant.\n  dims: 2d\nengine:\n  name: forjia\n";
        let game = Game::from_yaml(text).unwrap();
        assert_eq!(
            game,
            Game { name: "moss".into(), pitch: "A small plant.".into(), engine: "forjia".into() }
        );
    }

    #[test]
    fn a_yaml_that_grows_when_it_is_read_is_refused() {
        let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for level in 1..12 {
            let before = level - 1;
            let ten = vec![format!("*a{before}"); 10].join(", ");
            text.push_str(&format!("a{level}: &a{level} [{ten}]\n"));
        }
        assert!(Game::from_yaml(&text).is_err());
    }
}

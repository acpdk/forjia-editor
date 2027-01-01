//! What ForjIA and the game say, and what a play comes to.

use std::path::PathBuf;

use serde::Deserialize;

/// Something that happened in a play.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The game is open and is here.
    At(Place),
    /// The person clicked on the picture of the paused game.
    Pointed(Pointed),
    /// The game has closed, and its play is being repeated.
    Checking,
    /// Nothing more will come.
    Over(End),
}

/// Where a game is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Place {
    /// Ticks played.
    pub tick: u64,
    /// Whether it waits for an order.
    pub paused: bool,
    /// Whether a click on the paused game says what is there. Those that say their scene do.
    #[serde(default, rename = "scene", deserialize_with = "is_there")]
    pub can_point: bool,
}

fn is_there<'de, D: serde::Deserializer<'de>>(value: D) -> Result<bool, D::Error> {
    Ok(Option::<serde::de::IgnoredAny>::deserialize(value)?.is_some())
}

/// What the person pointed at in the game.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Pointed {
    /// Ticks played.
    pub tick: u64,
    /// The file of the level, from the folder of the game.
    pub scene: String,
    /// What is there: what is seen first, before what is behind it.
    #[serde(rename = "pointed")]
    pub things: Vec<Thing>,
}

/// One entity of the game.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Thing {
    /// Its name in the scene.
    pub entity: String,
    /// What the rules look for in it.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The place of it that was clicked, in metres.
    pub place: [f64; 3],
}

/// How a play ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// What the person did is in this file of the folder of the game.
    Saved(PathBuf, Proof),
    /// It was closed before the game opened.
    Cancelled,
    /// There is nothing to keep.
    Failed(Failure),
}

/// What came of repeating a play from its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof {
    /// It ended the same.
    Same,
    /// The file has only so many ticks, the first ones.
    Part(u64),
    /// It ended in another way: the rules depend on something that is not in the file, or the game
    /// changed while it was played.
    Different,
    /// It could not be repeated, for this reason.
    Unknown(String),
}

/// Why there is no play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The `forjia` command is not on this computer.
    NoForjia,
    /// The `forjia` command does not know how to open a game for the editor.
    OldForjia,
    /// The game did not close in time, so it was stopped.
    Stuck,
    /// In the words of ForjIA or of the game.
    Told(String),
}

/// One JSON answer of ForjIA or of the game.
#[derive(Deserialize)]
pub struct Answer {
    ok: bool,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    data: serde_json::Value,
    #[serde(default)]
    warnings: Vec<String>,
}

impl Answer {
    /// The reason of a failure: the mistakes one by one if it names them.
    fn reason(&self) -> String {
        let problems = self.data.get("problems").and_then(|problems| problems.as_array());
        let problems = problems.into_iter().flatten().filter_map(|problem| problem.as_str());
        let lines: Vec<&str> = [self.summary.as_str()].into_iter().chain(problems).collect();
        lines.join("\n")
    }

    fn number(&self, name: &str) -> Option<u64> {
        self.data.get(name)?.as_u64()
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.data.get(name)?.as_str()
    }
}

/// How ForjIA says that a game is opened.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Way {
    pub folder: PathBuf,
    pub program: PathBuf,
    /// Arguments that open it for a person.
    pub play: Vec<String>,
    /// Arguments that repeat what the person did.
    pub repeat: Vec<String>,
}

impl Way {
    /// Reads the answer of `forjia engine play`.
    pub fn from_answer(text: &str) -> Result<Self, Failure> {
        // A version without this operation writes its help somewhere else, and no answer.
        let answer: Answer = serde_json::from_str(text).map_err(|_| Failure::OldForjia)?;
        if !answer.ok {
            return Err(Failure::Told(answer.reason()));
        }
        serde_json::from_value(answer.data).map_err(|_| Failure::OldForjia)
    }
}

/// A line that the game writes.
pub enum Line {
    At(Place),
    Pointed(Pointed),
    Last(Answer),
    /// Something else, such as an order that it did not understand.
    Other,
}

impl Line {
    pub fn of(text: &str) -> Self {
        // It is also a place.
        if let Ok(pointed) = serde_json::from_str(text) {
            return Self::Pointed(pointed);
        }
        if let Ok(place) = serde_json::from_str(text) {
            return Self::At(place);
        }
        serde_json::from_str(text).map_or(Self::Other, Self::Last)
    }
}

/// The file with the play that the game saved, or why it saved none.
pub fn saved(answer: Answer) -> Result<(PathBuf, Answer), Failure> {
    if !answer.ok {
        // The file, if there is one, is worth knowing too.
        let lines = [answer.reason()].into_iter().chain(answer.text("inputs").map(str::to_owned));
        return Err(Failure::Told(lines.collect::<Vec<_>>().join("\n")));
    }
    match answer.text("inputs") {
        Some(file) => Ok((file.into(), answer)),
        None => Err(Failure::Told(answer.warnings.join("\n"))),
    }
}

/// Compares how a game ended with how it ends when its play is repeated.
pub fn compare(played: &Answer, repeated: &str) -> Proof {
    let Ok(repeated) = serde_json::from_str::<Answer>(repeated) else {
        return Proof::Unknown(String::new());
    };
    if !repeated.ok {
        return Proof::Unknown(repeated.summary);
    }
    let ticks = (played.number("tick"), played.number("saved_ticks"), repeated.number("tick"));
    match ticks {
        // How the whole play ended says nothing about its first part.
        (Some(all), Some(saved), Some(part)) if saved < all && part == saved => Proof::Part(part),
        (Some(all), Some(saved), Some(same)) if saved == all && same == all => {
            match (played.text("hash"), repeated.text("hash")) {
                (Some(one), Some(other)) if one == other => Proof::Same,
                _ => Proof::Different,
            }
        }
        _ => Proof::Different,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Answer {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn forjia_says_how_a_game_is_opened_or_why_it_cannot() {
        let text = r#"{"ok": true, "summary": "", "data": {"folder": "/g", "program": "/g/p",
            "inputs": "a.json", "play": ["play"], "repeat": ["run"]}}"#;
        let way = Way::from_answer(text).unwrap();
        assert_eq!((way.folder, way.program), ("/g".into(), "/g/p".into()));
        assert_eq!((way.play, way.repeat), (vec!["play".to_owned()], vec!["run".to_owned()]));
        for old in ["", "usage: forjia", r#"{"ok": true, "data": {"steps": []}}"#] {
            assert_eq!(Way::from_answer(old), Err(Failure::OldForjia), "{old}");
        }
        let wrong = r#"{"ok": false, "summary": "It does not compile.",
            "data": {"problems": ["a.rs:1: no", "b.rs:2: no"]}}"#;
        let told = Failure::Told("It does not compile.\na.rs:1: no\nb.rs:2: no".into());
        assert_eq!(Way::from_answer(wrong), Err(told));
    }

    #[test]
    fn a_line_of_the_game_is_a_place_or_its_last_answer() {
        let place = Line::of(r#"{"tick": 7, "paused": true, "status": "won", "level": null}"#);
        assert!(matches!(place, Line::At(Place { tick: 7, paused: true, can_point: false })));
        let place = Line::of(r#"{"tick": 7, "paused": true, "scene": "a.json"}"#);
        assert!(matches!(place, Line::At(Place { tick: 7, paused: true, can_point: true })));
        assert!(matches!(Line::of(r#"{"ok": true, "data": {}}"#), Line::Last(_)));
        assert!(matches!(Line::of(r#"{"error": "no such order"}"#), Line::Other));
        assert!(matches!(Line::of("a word of the rules"), Line::Other));
    }

    #[test]
    fn what_the_person_points_at_comes_with_its_scene_and_its_tick() {
        let line = Line::of(
            r#"{"tick": 7, "paused": true, "status": "playing", "level": null, "scene": "a.json",
            "pointed": [{"entity": "coin_1", "tags": ["coin"], "place": [0.5, 1, -2]}]}"#,
        );
        let Line::Pointed(pointed) = line else { panic!("it is no place") };
        assert_eq!((pointed.tick, &*pointed.scene), (7, "a.json"));
        let thing =
            Thing { entity: "coin_1".into(), tags: vec!["coin".into()], place: [0.5, 1.0, -2.0] };
        assert_eq!(pointed.things, [thing]);
    }

    #[test]
    fn a_play_that_was_not_saved_says_why() {
        let (file, _) = saved(answer(r#"{"ok": true, "data": {"inputs": "a.json"}}"#)).unwrap();
        assert_eq!(file, PathBuf::from("a.json"));
        let none = answer(r#"{"ok": true, "data": {}, "warnings": ["it was not saved"]}"#);
        assert_eq!(saved(none).err(), Some(Failure::Told("it was not saved".into())));
        let stopped = answer(r#"{"ok": false, "summary": "the rules stopped"}"#);
        assert_eq!(saved(stopped).err(), Some(Failure::Told("the rules stopped".into())));
        let kept = answer(r#"{"ok": false, "summary": "no level", "data": {"inputs": "a.json"}}"#);
        assert_eq!(saved(kept).err(), Some(Failure::Told("no level\na.json".into())));
    }

    #[test]
    fn a_play_is_the_same_only_with_the_same_ticks_and_hash() {
        let ended = |tick: u64, hash: &str| {
            let data = format!(r#"{{"tick": {tick}, "hash": "{hash}", "saved_ticks": 9}}"#);
            format!(r#"{{"ok": true, "data": {data}}}"#)
        };
        let played = answer(&ended(9, "a"));
        // A longer play, of which the file has nine ticks.
        let long = answer(&ended(20, "z"));
        assert_eq!(compare(&long, &ended(9, "a")), Proof::Part(9));
        assert_eq!(compare(&long, &ended(8, "a")), Proof::Different);
        assert_eq!(compare(&long, &ended(20, "z")), Proof::Different);
        assert_eq!(compare(&played, &ended(9, "a")), Proof::Same);
        assert_eq!(compare(&played, &ended(9, "b")), Proof::Different);
        assert_eq!(compare(&played, &ended(8, "a")), Proof::Different);
        assert_eq!(compare(&played, &ended(10, "a")), Proof::Different);
        let empty = r#"{"ok": true, "data": {}}"#;
        assert_eq!(compare(&answer(empty), empty), Proof::Different);
        let failed = r#"{"ok": false, "summary": "too long"}"#;
        assert_eq!(compare(&played, failed), Proof::Unknown("too long".into()));
        assert_eq!(compare(&played, "no"), Proof::Unknown(String::new()));
    }
}

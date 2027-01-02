//! One picture of the whole game, taken again and again while agents change it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::game::{Game, Level, Progression};
use crate::plan::Plan;
use crate::runs::{BotRun, Runs};
use crate::text::{read_bounded, read_json};

const GAME_FILE: &str = "game.yaml";
const PLAN_FILE: &str = ".forjia/plan.json";
const LEVELS_FILE: &str = "docs/levels/progression.json";
const RUNS_FOLDER: &str = ".forjia/bot-runs";
/// How `game.yaml` names ForjIA Engine.
const FORJIA_ENGINE: &str = "forjia";

/// The game at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// Name, pitch and engine.
    pub game: Game,
    /// Tasks and phases.
    pub plan: Plan,
    /// Levels in the order they are played; empty until they are designed.
    pub levels: Vec<Level>,
    /// The newest play of the bot in each level, by the id of the level.
    pub runs: BTreeMap<String, BotRun>,
    /// Files that cannot be read now, as `file: why`. What they said before is still shown.
    pub problems: Vec<String>,
}

/// Why a folder cannot be opened.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// It has no `game.yaml`.
    NotAGame,
    /// Its `game.yaml` cannot be read.
    Unreadable(String),
    /// The game is made with another engine, named here.
    OtherEngine(String),
}

impl fmt::Display for OpenError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAGame => write!(out, "no {GAME_FILE} in this folder"),
            Self::Unreadable(why) => write!(out, "{GAME_FILE}: {why}"),
            Self::OtherEngine(name) => write!(out, "the engine is `{name}`, not `{FORJIA_ENGINE}`"),
        }
    }
}

impl std::error::Error for OpenError {}

/// Reads a game as often as asked, and keeps the last good state of each file.
pub struct Reader {
    root: PathBuf,
    runs: Runs,
    last: Snapshot,
}

impl Reader {
    /// Opens the folder of a game.
    ///
    /// # Errors
    ///
    /// The folder holds no game, or the game is not made with ForjIA Engine.
    pub fn open(root: &Path) -> Result<Self, OpenError> {
        let game = read_game(root)?;
        let last = Snapshot { game, ..Snapshot::default() };
        Ok(Self { root: root.to_owned(), runs: Runs::default(), last })
    }

    /// The game now. A file that is missing or half written leaves its part as it was.
    pub fn read(&mut self) -> Snapshot {
        let mut problems = Vec::new();
        match read_game(&self.root) {
            Ok(game) => self.last.game = game,
            Err(error) => problems.push(error.to_string()),
        }
        let plan = read_json::<Plan>(&self.root.join(PLAN_FILE)).and_then(|plan| {
            let plan = plan.unwrap_or_default();
            plan.problem().map_or(Ok(plan), Err)
        });
        match plan {
            Ok(plan) => self.last.plan = plan,
            Err(why) => problems.push(format!("{PLAN_FILE}: {why}")),
        }
        match read_json::<Progression>(&self.root.join(LEVELS_FILE)) {
            Ok(file) => self.last.levels = file.map(|file| file.levels).unwrap_or_default(),
            Err(why) => problems.push(format!("{LEVELS_FILE}: {why}")),
        }
        self.last.runs = self.runs.newest(&self.root.join(RUNS_FOLDER));
        self.last.problems = problems;
        self.last.clone()
    }
}

fn read_game(root: &Path) -> Result<Game, OpenError> {
    let text = read_bounded(&root.join(GAME_FILE)).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => OpenError::NotAGame,
        _ => OpenError::Unreadable(error.to_string()),
    })?;
    let game = Game::from_yaml(&text).map_err(OpenError::Unreadable)?;
    if game.engine == FORJIA_ENGINE { Ok(game) } else { Err(OpenError::OtherEngine(game.engine)) }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const GAME: &str = "game: {name: moss, pitch: A small plant.}\nengine: {name: forjia}\n";

    fn game() -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        write(&folder, GAME_FILE, GAME);
        folder
    }

    fn write(folder: &TempDir, file: &str, text: &str) {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn open_error(folder: &TempDir) -> OpenError {
        Reader::open(folder.path()).err().unwrap()
    }

    #[test]
    fn only_a_game_made_with_forjia_engine_opens() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(open_error(&folder), OpenError::NotAGame);
        write(&folder, GAME_FILE, "game: {name: moss}\nengine: {name: godot}\n");
        assert_eq!(open_error(&folder), OpenError::OtherEngine("godot".into()));
        assert!(open_error(&folder).to_string().contains("`godot`"));
        write(&folder, GAME_FILE, "game: [");
        assert!(matches!(open_error(&folder), OpenError::Unreadable(_)));
    }

    #[test]
    fn a_game_without_a_plan_yet_is_empty_and_has_no_problem() {
        let folder = game();
        let snapshot = Reader::open(folder.path()).unwrap().read();
        assert_eq!((snapshot.game.name.as_str(), snapshot.plan.tasks.len()), ("moss", 0));
        assert_eq!(snapshot.problems, Vec::<String>::new());
    }

    #[test]
    fn a_game_that_breaks_after_it_is_opened_is_still_shown() {
        let folder = game();
        let mut reader = Reader::open(folder.path()).unwrap();
        write(&folder, GAME_FILE, "game: [");
        fs::create_dir_all(folder.path().join(PLAN_FILE)).unwrap();
        let snapshot = reader.read();
        assert_eq!(snapshot.game.name, "moss");
        assert_eq!(snapshot.problems.len(), 2, "{:?}", snapshot.problems);
    }

    #[test]
    fn a_plan_that_is_half_written_leaves_the_last_good_one() {
        let folder = game();
        let mut reader = Reader::open(folder.path()).unwrap();
        write(&folder, PLAN_FILE, r#"{"tasks": [{"id": "a"}]}"#);
        assert_eq!(reader.read().plan.tasks.len(), 1);
        for broken in [r#"{"tasks": [{"id"#, "", "[]", r#"{"tasks": [{"id": "b"}, {"id": "b"}]}"#] {
            write(&folder, PLAN_FILE, broken);
            let snapshot = reader.read();
            assert_eq!(snapshot.plan.tasks[0].id, "a", "{broken}");
            assert_eq!(snapshot.problems.len(), 1, "{broken}");
        }
        write(&folder, PLAN_FILE, r#"{"tasks": []}"#);
        assert_eq!(reader.read().plan.tasks.len(), 0);
    }

    #[test]
    fn a_file_over_the_limit_is_refused_without_reading_it_whole() {
        assert_eq!(crate::MAX_FILE_BYTES, 16_777_216);
        let folder = game();
        let file = fs::File::create(folder.path().join("big.json")).unwrap();
        file.set_len(crate::MAX_FILE_BYTES + 1).unwrap();
        let error = read_bounded(&folder.path().join("big.json")).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::FileTooLarge);
        file.set_len(crate::MAX_FILE_BYTES).unwrap();
        assert!(read_bounded(&folder.path().join("big.json")).is_ok());
    }

    #[test]
    fn each_level_shows_its_newest_play_and_picture() {
        let folder = game();
        let result = |run: &str, level: &str| {
            let text = format!(r#"{{"level": "{level}", "passed": true}}"#);
            write(&folder, &format!("{RUNS_FOLDER}/{run}/result.json"), &text);
        };
        let time = |seconds| std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        let set_time = |file: &str, seconds: u64| {
            let path = folder.path().join(RUNS_FOLDER).join(file);
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(time(seconds))
                .unwrap();
        };
        result("old", "level-01");
        result("new", "level-01");
        set_time("old/result.json", 100);
        set_time("new/result.json", 200);
        for (picture, seconds) in [("a.png", 20), ("b.png", 10), ("c.txt", 30)] {
            write(&folder, &format!("{RUNS_FOLDER}/new/captures/{picture}"), "");
            set_time(&format!("new/captures/{picture}"), seconds);
        }
        write(&folder, &format!("{RUNS_FOLDER}/broken/result.json"), "{");

        let mut reader = Reader::open(folder.path()).unwrap();
        for _ in 0..2 {
            let snapshot = reader.read();
            let run = &snapshot.runs["level-01"];
            assert_eq!(run.at, time(200));
            assert!(run.capture.as_ref().unwrap().0.ends_with("a.png"));
            assert_eq!(snapshot.runs.len(), 1);
        }
        // A play is read again only when its time says that it is another.
        result("new", "level-02");
        set_time("new/result.json", 200);
        assert_eq!(reader.read().runs["level-01"].at, time(200));
        set_time("new/result.json", 201);
        let runs = reader.read().runs;
        assert_eq!((runs["level-01"].at, runs["level-02"].at), (time(100), time(201)));
        fs::remove_dir_all(folder.path().join(RUNS_FOLDER).join("new")).unwrap();
        assert_eq!(reader.read().runs.len(), 1);
    }

    #[test]
    fn a_play_of_several_routes_at_once_is_found_in_its_batch() {
        let folder = game();
        for (run, level) in [("batch-1/a", "level-01"), ("batch-1/b", "level-02"), ("old/c", "no")]
        {
            let text = format!(r#"{{"level": "{level}"}}"#);
            write(&folder, &format!("{RUNS_FOLDER}/{run}/result.json"), &text);
        }
        write(&folder, &format!("{RUNS_FOLDER}/batch-1/a/captures/end.png"), "");
        let runs = Reader::open(folder.path()).unwrap().read().runs;
        assert_eq!(runs.keys().collect::<Vec<_>>(), ["level-01", "level-02"]);
        assert!(runs["level-01"].capture.is_some());
    }
}

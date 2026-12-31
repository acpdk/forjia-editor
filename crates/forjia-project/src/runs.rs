//! What the bot of ForjIA did in each level, from `.forjia/bot-runs/<run>/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use crate::text::read_json;

/// Folders looked at in each reading. ForjIA adds one for each play and never deletes them.
const MAX_RUNS: usize = 5_000;
const MAX_CAPTURES: usize = 1_000;

/// The newest play of one level by the bot.
#[derive(Clone, Debug, PartialEq)]
pub struct BotRun {
    /// Whether the bot reached the goal without cheats.
    pub passed: bool,
    /// Why the play ended, in ForjIA's words.
    pub reason: String,
    /// How long it played.
    pub seconds: f64,
    /// Its newest picture and when it was written.
    pub capture: Option<(PathBuf, SystemTime)>,
}

#[derive(Clone, Deserialize)]
struct ResultFile {
    level: String,
    #[serde(default)]
    passed: bool,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    seconds: f64,
}

/// Remembers the results already read, because a finished play never changes.
#[derive(Default)]
pub(crate) struct Runs {
    read: BTreeMap<PathBuf, (SystemTime, Option<ResultFile>)>,
}

impl Runs {
    /// The newest play of each level, by the id of the level.
    pub(crate) fn newest(&mut self, folder: &Path) -> BTreeMap<String, BotRun> {
        let mut plays = Vec::new();
        let mut seen = BTreeMap::new();
        for run in fs::read_dir(folder).into_iter().flatten().flatten().take(MAX_RUNS) {
            let run = run.path();
            let Some((at, result)) = self.result(&run) else { continue };
            seen.insert(run.clone(), (at, result.clone()));
            plays.extend(result.map(|result| (at, run, result)));
        }
        self.read = seen;
        plays.sort_by(|one, other| (one.0, &one.1).cmp(&(other.0, &other.1)));
        // The last play of each level takes the place of those before it.
        let newest: BTreeMap<String, (PathBuf, ResultFile)> = plays
            .into_iter()
            .map(|(_, run, result)| (result.level.clone(), (run, result)))
            .collect();
        newest.into_iter().map(|(level, (run, result))| (level, bot_run(&run, result))).collect()
    }

    fn result(&self, run: &Path) -> Option<(SystemTime, Option<ResultFile>)> {
        let file = run.join("result.json");
        let at = fs::metadata(&file).and_then(|data| data.modified()).ok()?;
        match self.read.get(run) {
            Some((known, result)) if *known == at => Some((at, result.clone())),
            // A result that is half written is read again once its time changes.
            _ => Some((at, read_json(&file).ok().flatten())),
        }
    }
}

fn bot_run(run: &Path, result: ResultFile) -> BotRun {
    BotRun {
        passed: result.passed,
        reason: result.reason,
        seconds: result.seconds,
        capture: newest_picture(&run.join("captures")),
    }
}

/// The paths inside `result.json` are not used: they are absolute, so they would leave the folder
/// of the game on another computer.
fn newest_picture(folder: &Path) -> Option<(PathBuf, SystemTime)> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .take(MAX_CAPTURES)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "png"))
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?.modified().ok()?)))
        .max_by(|one, other| (one.1, &one.0).cmp(&(other.1, &other.0)))
}

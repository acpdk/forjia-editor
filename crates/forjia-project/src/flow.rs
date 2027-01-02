//! The nine stages of a game and its levels, proven by the `forjia` command from the files of the game.
//!
//! The editor never decides that one of them has passed: it asks ForjIA, which checks it again.

use std::fmt;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer};

use crate::program::{find_program, program_folders};

/// Longest wait for the answer. A small game takes about half a second.
const TIME_LIMIT: Duration = Duration::from_secs(120);
/// Time that the answer of a program that is gone may take to arrive.
const TIME_TO_HEAR: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;
/// Without it, each question would open a black window over the editor.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Whether a stage has been proven.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StageState {
    /// Its checks pass.
    Passed,
    /// The first that fails: the one to work on.
    Current,
    /// It fails too, after the current one.
    Failing,
    /// Not checked, or in a state that this editor does not know.
    #[serde(other)]
    Pending,
}

/// One stage of a game.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Stage {
    /// Name of the stage, such as `kickoff` or `played`.
    pub id: String,
    /// Whether it has been proven.
    pub state: StageState,
    /// What is missing, in ForjIA's words.
    #[serde(default)]
    pub problems: Vec<String>,
}

/// Whether the bot of ForjIA proves that a level can be finished.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LevelState {
    /// It finished the level without cheats or errors.
    Passed,
    /// It tried and did not.
    Failed,
    /// It has not tried in a way that proves something.
    Unplayed,
    /// A state that this editor does not know.
    #[serde(other)]
    Unknown,
}

/// What ForjIA says of one level.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Verdict {
    /// Id of the level.
    pub id: String,
    /// Whether it can be finished.
    pub state: LevelState,
    /// Why it has not passed, in ForjIA's words.
    #[serde(default)]
    pub reason: String,
    /// How long the play that proves it took.
    #[serde(default)]
    pub seconds: Option<f64>,
}

/// Every stage that applies to a game, in order, and its levels.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Flow {
    /// The stages in order.
    pub stages: Vec<Stage>,
    /// The levels, or `None` when ForjIA cannot read them now or is too old to say it.
    #[serde(default, deserialize_with = "levels_or_none")]
    pub levels: Option<Vec<Verdict>>,
    /// Why ForjIA cannot read the levels now, in its words.
    #[serde(skip)]
    pub levels_problem: Option<String>,
    /// How the game is made: `oneshot`, `phased` or `guided`.
    #[serde(default)]
    mode: String,
    /// Whether ForjIA holds the agents to the stages. It says so only when it does not.
    #[serde(default = "yes")]
    enforced: bool,
}

fn yes() -> bool {
    true
}

/// Levels written in a way that this editor does not know hide only the levels, not the stages.
fn levels_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<Verdict>>, D::Error> {
    let levels = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(levels).ok())
}

/// Why the stages are not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlowError {
    /// The `forjia` command is not on this computer.
    NotInstalled,
    /// It gave no answer in time.
    TooSlow,
    /// It answered something else, described here.
    Failed(String),
}

impl fmt::Display for FlowError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled => write!(out, "the `forjia` command is not installed"),
            Self::TooSlow => write!(out, "`forjia` gave no answer in {} s", TIME_LIMIT.as_secs()),
            Self::Failed(why) => write!(out, "forjia: {why}"),
        }
    }
}

impl std::error::Error for FlowError {}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    summary: String,
    #[serde(default)]
    warnings: Vec<String>,
    data: serde_json::Value,
}

impl Flow {
    /// What ForjIA says of a level, if it says something.
    pub fn level(&self, id: &str) -> Option<&Verdict> {
        self.levels.iter().flatten().find(|level| level.id == id)
    }

    /// Whether an agent that is told to go on does it until every stage passes. In a guided game it
    /// waits for the person at each step.
    pub fn goes_on_by_itself(&self) -> bool {
        self.enforced
            && matches!(self.mode.as_str(), "oneshot" | "phased")
            && self.stages.iter().any(|stage| stage.state == StageState::Current)
    }

    /// The stages in one JSON answer of `forjia flow status --all`.
    fn from_answer(text: &str) -> Result<Self, FlowError> {
        let answer: Answer =
            serde_json::from_str(text).map_err(|error| FlowError::Failed(error.to_string()))?;
        // `ok` is false while any stage fails, so only the data tells an answer from an error.
        // An older ForjIA says nothing of the levels; `null` is that it cannot read them.
        let is_unreadable = answer.data.get("levels").is_some_and(serde_json::Value::is_null);
        let mut flow: Self =
            serde_json::from_value(answer.data).map_err(|_| FlowError::Failed(answer.summary))?;
        flow.levels_problem = is_unreadable.then(|| {
            let about_levels = |warning: &String| warning.contains("levels are not known");
            answer.warnings.into_iter().find(about_levels).unwrap_or_default()
        });
        Ok(flow)
    }
}

/// Asks the program `forjia` for the stages of the game in `root`. Blocks until it answers.
///
/// # Errors
///
/// The program is missing, does not answer in two minutes, or answers something else.
pub fn read_flow(forjia: &Path, root: &Path) -> Result<Flow, FlowError> {
    let mut command = forjia_command(forjia)?;
    command.args(["flow", "status", "--all", "--root"]).arg(root);
    let start = Instant::now();
    let answer = answer_of(command, &|| start.elapsed() >= TIME_LIMIT)?;
    Flow::from_answer(&answer)
}

/// The command `forjia`, without its arguments.
///
/// # Errors
///
/// The program is not on this computer.
pub fn forjia_command(forjia: &Path) -> Result<Command, FlowError> {
    Ok(Command::new(whole_path(forjia, &program_folders())?))
}

/// Where the program is. Only the name is looked for; the person chose any other path.
fn whole_path(forjia: &Path, folders: &[PathBuf]) -> Result<PathBuf, FlowError> {
    match forjia.to_str() {
        Some(name) if forjia.components().count() == 1 => {
            find_program(folders, name).ok_or(FlowError::NotInstalled)
        }
        _ => Ok(forjia.to_owned()),
    }
}

/// Runs a program without a window of its own.
pub fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _: &Command = command;
}

/// What a program writes until it ends. Blocks until then, or until `gives_up`, which stops it.
///
/// # Errors
///
/// The program does not start, is stopped or writes something that is no text.
pub fn answer_of(mut command: Command, gives_up: &dyn Fn() -> bool) -> Result<String, FlowError> {
    hide_console(&mut command);
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let mut child = child.map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => FlowError::NotInstalled,
        _ => FlowError::Failed(error.to_string()),
    })?;
    // Read while it runs: a program that fills the pipe waits for a reader.
    let output = child.stdout.take();
    let (send, answer) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let read = output
            .ok_or_else(|| io::Error::other("no output"))
            .and_then(|output| output.take(MAX_ANSWER_BYTES).read_to_string(&mut text));
        send.send(read.map(|_| text))
    });
    wait(&mut child, gives_up)?;
    // Another program that it started can keep its output open for ever.
    match answer.recv_timeout(TIME_TO_HEAR) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(FlowError::Failed(error.to_string())),
        Err(_) => Err(FlowError::Failed("its answer could not be read".into())),
    }
}

fn wait(child: &mut Child, gives_up: &dyn Fn() -> bool) -> Result<(), FlowError> {
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if !gives_up() => thread::sleep(POLL),
            Ok(None) => {
                stop(child);
                return Err(FlowError::TooSlow);
            }
            Err(error) => {
                stop(child);
                return Err(FlowError::Failed(error.to_string()));
            }
        }
    }
}

fn stop(child: &mut Child) {
    // Both fail only when the program has already ended, which is what this wants.
    drop(child.kill());
    drop(child.wait());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_stages_are_asked_of_the_program_that_was_chosen() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("forjia");
        let text = r#"#!/bin/sh
[ "$1 $2" = "flow status" ] && echo '{"ok": true, "summary": "", "data": {"stages": []}}'"#;
        std::fs::write(&program, text).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(read_flow(&program, folder.path()).unwrap().stages.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn what_a_program_started_does_not_hold_its_answer() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & echo done"]);
        let start = Instant::now();
        assert!(matches!(answer_of(command, &|| false), Err(FlowError::Failed(_))));
        assert!(start.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn a_failing_game_still_answers_with_its_stages() {
        let text = r#"{"ok": false, "summary": "Stage design is not done.", "data": {"stages": [
            {"id": "plan", "title": "The plan", "state": "passed", "problems": []},
            {"id": "design", "state": "current", "problems": ["docs/mechanics.json is missing"]},
            {"id": "fun", "state": "pending"}]}}"#;
        let flow = Flow::from_answer(text).unwrap();
        let states: Vec<StageState> = flow.stages.iter().map(|stage| stage.state).collect();
        assert_eq!(states, [StageState::Passed, StageState::Current, StageState::Pending]);
        assert_eq!(flow.stages[1].problems, ["docs/mechanics.json is missing"]);
    }

    #[test]
    fn each_level_has_the_verdict_of_forjia() {
        let text = r#"{"data": {"stages": [], "levels": [
            {"id": "a", "state": "passed", "reason": "", "seconds": 5, "result": "a/result.json"},
            {"id": "b", "state": "failed", "reason": "died", "seconds": null},
            {"id": "c", "state": "unplayed"}, {"id": "d", "state": "new"}]}}"#;
        let flow = Flow::from_answer(text).unwrap();
        let state = |id| flow.level(id).map(|level| level.state);
        let states = [LevelState::Passed, LevelState::Failed, LevelState::Unplayed];
        assert_eq!(["a", "b", "c"].map(state), states.map(Some));
        assert_eq!((state("d"), state("e")), (Some(LevelState::Unknown), None));
        assert_eq!(flow.level("a").unwrap().seconds, Some(5.0));
        assert_eq!(flow.level("b").unwrap().reason, "died");
    }

    #[test]
    fn levels_that_are_not_known_leave_the_stages() {
        for levels in ["", r#", "levels": null"#, r#", "levels": [{"id": 1}]"#] {
            let stages = r#""stages": [{"id": "plan", "state": "current"}]"#;
            let flow = Flow::from_answer(&format!(r#"{{"data": {{{stages}{levels}}}}}"#)).unwrap();
            assert_eq!((flow.stages.len(), &flow.levels), (1, &None), "{levels}");
            assert_eq!(flow.levels_problem.is_some(), levels.contains("null"), "{levels}");
        }
        let text = r#"{"warnings": ["another", "The levels are not known: a.json is broken"],
            "data": {"stages": [], "levels": null}}"#;
        let problem = Flow::from_answer(text).unwrap().levels_problem.unwrap();
        assert!(problem.ends_with("a.json is broken"));
    }

    #[test]
    fn an_agent_goes_on_by_itself_only_where_forjia_holds_it() {
        for (state, rest, goes_on) in [
            ("current", r#""mode": "oneshot""#, true),
            ("current", r#""mode": "phased""#, true),
            ("current", r#""mode": "guided""#, false),
            ("current", r#""mode": "oneshot", "enforced": false"#, false),
            ("passed", r#""mode": "oneshot""#, false),
        ] {
            let stages = format!(r#""stages": [{{"id": "plan", "state": "{state}"}}]"#);
            let flow = Flow::from_answer(&format!(r#"{{"data": {{{stages}, {rest}}}}}"#)).unwrap();
            assert_eq!(flow.goes_on_by_itself(), goes_on, "{state} {rest}");
        }
    }

    #[test]
    fn an_error_is_told_in_the_words_of_forjia() {
        let text = r#"{"ok": false, "summary": "No game here.", "data": {}}"#;
        assert_eq!(Flow::from_answer(text), Err(FlowError::Failed("No game here.".into())));
        assert!(matches!(Flow::from_answer("Traceback"), Err(FlowError::Failed(_))));
    }

    #[test]
    fn a_missing_forjia_is_told_apart_from_one_that_fails() {
        let missing = read_flow(Path::new("no-such-program-as-this"), Path::new("."));
        assert_eq!(missing, Err(FlowError::NotInstalled));
        let gone = tempfile::tempdir().unwrap().path().join("forjia");
        assert_eq!(read_flow(&gone, Path::new(".")), Err(FlowError::NotInstalled));
        assert!(FlowError::NotInstalled.to_string().contains("not installed"));
        assert!(FlowError::TooSlow.to_string().contains("120 s"));
        assert!(FlowError::Failed("No game here.".into()).to_string().contains("No game here."));
    }

    #[test]
    fn only_a_name_is_looked_for() {
        let folder = tempfile::tempdir().unwrap();
        for path in [folder.path().join("forjia"), "here/forjia".into()] {
            assert_eq!(whole_path(&path, &[]), Ok(path));
        }
        assert_eq!(whole_path(Path::new("forjia"), &[]), Err(FlowError::NotInstalled));
        #[cfg(unix)]
        assert_eq!(whole_path(Path::new("sh"), &["/bin".into()]), Ok("/bin/sh".into()));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_never_answers_is_stopped() {
        let mut command = Command::new("sleep");
        command.arg("5");
        let start = Instant::now();
        let is_late = || start.elapsed() > Duration::from_millis(100);
        assert_eq!(answer_of(command, &is_late), Err(FlowError::TooSlow));
        assert!(start.elapsed() < Duration::from_secs(4));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_stopped_does_not_stay_behind() {
        let mut child = Command::new("sleep").arg("5").spawn().unwrap();
        stop(&mut child);
        assert!(child.try_wait().unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn an_answer_larger_than_a_pipe_arrives_whole() {
        let mut command = Command::new("head");
        command.args(["-c", "3000000", "/dev/zero"]);
        assert_eq!(answer_of(command, &|| false).unwrap().len(), 3_000_000);
    }
}

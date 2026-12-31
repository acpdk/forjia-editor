//! The nine stages of a game, proven by the `forjia` command from the files of the game.
//!
//! The editor never decides that a stage has passed: it asks ForjIA, which checks it again.

use std::fmt;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::program::{find_program, program_folders};

/// Longest wait for the answer. A small game takes about half a second.
const TIME_LIMIT: Duration = Duration::from_secs(120);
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

/// Every stage that applies to a game, in order.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Flow {
    /// The stages in order.
    pub stages: Vec<Stage>,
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
    data: serde_json::Value,
}

impl Flow {
    /// The stages in one JSON answer of `forjia flow status --all`.
    fn from_answer(text: &str) -> Result<Self, FlowError> {
        let answer: Answer =
            serde_json::from_str(text).map_err(|error| FlowError::Failed(error.to_string()))?;
        // `ok` is false while any stage fails, so only the data tells an answer from an error.
        serde_json::from_value(answer.data).map_err(|_| FlowError::Failed(answer.summary))
    }
}

/// Asks the program `forjia` for the stages of the game in `root`. Blocks until it answers.
///
/// # Errors
///
/// The program is missing, does not answer in two minutes, or answers something else.
pub fn read_flow(forjia: &Path, root: &Path) -> Result<Flow, FlowError> {
    let mut command = Command::new(whole_path(forjia, &program_folders())?);
    command.args(["flow", "status", "--all", "--root"]).arg(root);
    let answer = answer_of(command, TIME_LIMIT)?;
    Flow::from_answer(&answer)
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

fn answer_of(mut command: Command, limit: Duration) -> Result<String, FlowError> {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let mut child = child.map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => FlowError::NotInstalled,
        _ => FlowError::Failed(error.to_string()),
    })?;
    // Read while it runs: a program that fills the pipe waits for a reader.
    let output = child.stdout.take();
    let reading = thread::spawn(move || {
        let mut text = String::new();
        let output = output.ok_or_else(|| io::Error::other("no output"))?;
        output.take(MAX_ANSWER_BYTES).read_to_string(&mut text)?;
        Ok::<String, io::Error>(text)
    });
    wait(&mut child, limit)?;
    match reading.join() {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(FlowError::Failed(error.to_string())),
        Err(_) => Err(FlowError::Failed("its answer could not be read".into())),
    }
}

fn wait(child: &mut Child, limit: Duration) -> Result<(), FlowError> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if start.elapsed() < limit => thread::sleep(POLL),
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
        assert_eq!(answer_of(command, Duration::from_millis(100)), Err(FlowError::TooSlow));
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
        assert_eq!(answer_of(command, TIME_LIMIT).unwrap().len(), 3_000_000);
    }
}

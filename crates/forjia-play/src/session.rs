//! One play, in threads of its own.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TrySendError};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use forjia_project::{FlowError, answer_of, forjia_command, hide_console};

use crate::wire::{Answer, End, Event, Failure, Line, Proof, Way, compare, saved};

/// Time that a game has to save its play and close. After it, it is killed.
const TIME_TO_LEAVE: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);
/// Time that the last words of a program that is gone may take to arrive.
const TIME_TO_HEAR: Duration = Duration::from_secs(2);
/// Events that wait for the window. Places beyond them are lost, which only a game that floods does.
const MAX_WAITING: usize = 1000;
const MAX_LINE_BYTES: u64 = 4_194_304;

/// What the person asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Wait.
    Pause,
    /// Go on.
    Resume,
    /// Play one tick and wait.
    Step,
    /// Save the play and close.
    Close,
}

impl Order {
    /// The line that the game reads.
    fn line(self) -> &'static str {
        match self {
            Self::Pause => "{\"order\": \"pause\"}\n",
            Self::Resume => "{\"order\": \"resume\"}\n",
            Self::Step => "{\"order\": \"step\", \"ticks\": 1}\n",
            Self::Close => "{\"order\": \"close\"}\n",
        }
    }
}

/// A game that is being prepared, played or checked. Dropping it closes the game, which saves the play.
pub struct Session {
    /// What happens, in order.
    pub events: Receiver<Event>,
    orders: Sender<Order>,
    /// When the person asked to close the game.
    closing: Since,
    /// When nobody waits for the play any more.
    left: Since,
    thread: Option<JoinHandle<()>>,
}

#[derive(Clone, Default)]
struct Since(Arc<OnceLock<Instant>>);

impl Since {
    fn set(&self) {
        self.0.get_or_init(Instant::now);
    }

    fn is_set(&self) -> bool {
        self.0.get().is_some()
    }

    fn is_late(&self) -> bool {
        self.0.get().is_some_and(|since| since.elapsed() > TIME_TO_LEAVE)
    }
}

impl Session {
    /// Asks the program `forjia` to get the game in `root` ready and opens it. `wake` is called after
    /// each event.
    pub fn start(forjia: &Path, root: &Path, wake: impl Fn() + Clone + Send + 'static) -> Self {
        let (send, events) = mpsc::sync_channel(MAX_WAITING);
        let (orders, on_order) = mpsc::channel();
        let (closing, left) = (Since::default(), Since::default());
        let play = Play {
            forjia: forjia.to_owned(),
            root: root.to_owned(),
            closing: closing.clone(),
            left: left.clone(),
            tell: move |event| {
                // The last ones wait for room. It fails only when nobody waits for the play.
                if let Err(TrySendError::Full(event @ (Event::Checking | Event::Over(_)))) =
                    send.try_send(event)
                {
                    drop(send.send(event));
                }
                wake();
            },
        };
        let thread = thread::spawn(move || {
            let end = play.run(on_order).unwrap_or_else(End::Failed);
            (play.tell)(Event::Over(end));
        });
        Self { events, orders, closing, left, thread: Some(thread) }
    }

    /// A play without a game, for tests: what happens and what is asked.
    #[cfg(any(test, feature = "pretend"))]
    pub fn pretend() -> (Self, mpsc::SyncSender<Event>, Receiver<Order>) {
        let (send, events) = mpsc::sync_channel(MAX_WAITING);
        let (orders, on_order) = mpsc::channel();
        let (closing, left) = (Since::default(), Since::default());
        (Self { events, orders, closing, left, thread: None }, send, on_order)
    }

    /// Gives an order to the game. Before it opens, closing it stops what gets it ready.
    pub fn order(&self, order: Order) {
        if order == Order::Close {
            self.closing.set();
        }
        // It fails only when the game is gone, which an event tells.
        let _is_sent = self.orders.send(order).is_ok();
    }

    /// Closes the game without checking its play. It is gone when what this returns is over, in a
    /// little more than five seconds at most.
    pub fn close(mut self) -> Closing {
        Closing(self.thread.take())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.closing.set();
        self.left.set();
        // Then the orders end, and with them the input of the game, which closes it.
    }
}

/// A game that is closing. The program has to wait for it before it ends too, or one that does not
/// answer could stay.
#[must_use]
pub struct Closing(Option<JoinHandle<()>>);

impl Closing {
    /// Whether the game is gone.
    pub fn is_over(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits until the game is gone.
    pub fn wait(self) {
        if let Some(thread) = self.0 {
            // A panic there has already ended the play.
            drop(thread.join());
        }
    }
}

struct Play<T> {
    forjia: PathBuf,
    root: PathBuf,
    closing: Since,
    left: Since,
    tell: T,
}

impl<T: Fn(Event) + Clone + Send + 'static> Play<T> {
    fn run(&self, orders: Receiver<Order>) -> Result<End, Failure> {
        let mut ask = forjia_command(&self.forjia).map_err(|error| failure_of(&error))?;
        ask.args(["engine", "play"]).current_dir(&self.root);
        let asked = answer_of(ask, &|| self.closing.is_set());
        if self.closing.is_set() {
            return Ok(End::Cancelled);
        }
        let way = Way::from_answer(&asked.map_err(|error| failure_of(&error))?)?;
        let (file, played) = saved(self.play(&way, orders)?)?;
        if self.left.is_set() {
            return Ok(End::Saved(file, Proof::Unknown(String::new())));
        }
        (self.tell)(Event::Checking);
        let mut repeat = Command::new(&way.program);
        repeat.args(&way.repeat).current_dir(&way.folder);
        let proof = match answer_of(repeat, &|| self.left.is_set()) {
            Ok(repeated) => compare(&played, &repeated),
            Err(error) => Proof::Unknown(error.to_string()),
        };
        Ok(End::Saved(file, proof))
    }

    /// Opens the game and waits until it closes. Returns its last answer.
    fn play(&self, way: &Way, orders: Receiver<Order>) -> Result<Answer, Failure> {
        let mut command = Command::new(&way.program);
        command.args(&way.play).current_dir(&way.folder);
        hide_console(&mut command);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut game = command.spawn().map_err(|error| Failure::Told(error.to_string()))?;
        // Both are there because they were asked for. They have threads of their own because a game
        // that does not answer would hold this one.
        if let Some(input) = game.stdin.take() {
            thread::spawn(move || give(input, &orders));
        }
        let tell = self.tell.clone();
        let output = game.stdout.take();
        let (send, last) = mpsc::channel();
        thread::spawn(move || send.send(output.and_then(|output| listen(output, &tell))).is_ok());
        let is_stuck = self.wait(&mut game);
        // A program that the game started can keep its output open for ever.
        let last = last.recv_timeout(TIME_TO_HEAR).ok().flatten();
        last.ok_or_else(|| match is_stuck {
            Ok(true) => Failure::Stuck,
            Ok(false) => Failure::Told("the game closed without an answer".into()),
            Err(error) => Failure::Told(error.to_string()),
        })
    }

    /// Waits until the game closes. Returns whether it had to be killed.
    fn wait(&self, game: &mut Child) -> std::io::Result<bool> {
        while game.try_wait()?.is_none() {
            if self.closing.is_late() {
                game.kill()?;
                game.wait()?;
                return Ok(true);
            }
            thread::sleep(POLL);
        }
        Ok(false)
    }
}

/// Writes the orders until nobody gives them, which closes the input, or the game is gone.
fn give(mut input: ChildStdin, orders: &Receiver<Order>) {
    for order in orders {
        if input.write_all(order.line().as_bytes()).is_err() {
            return;
        }
    }
}

/// Tells where the game is until its last answer.
fn listen(output: ChildStdout, tell: &impl Fn(Event)) -> Option<Answer> {
    let mut output = BufReader::new(output);
    loop {
        let mut line = Vec::new();
        let read = output.by_ref().take(MAX_LINE_BYTES).read_until(b'\n', &mut line).ok()?;
        if read == 0 {
            return None;
        }
        match Line::of(&String::from_utf8_lossy(&line)) {
            Line::At(place) => tell(Event::At(place)),
            Line::Pointed(pointed) => tell(Event::Pointed(pointed)),
            Line::Last(answer) => return Some(answer),
            Line::Other => {}
        }
    }
}

fn failure_of(error: &FlowError) -> Failure {
    match error {
        FlowError::NotInstalled => Failure::NoForjia,
        _ => Failure::Told(error.to_string()),
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use tempfile::TempDir;

    use super::*;
    use crate::wire::{Place, Pointed};

    const LONG: Duration = Duration::from_secs(20);
    /// Says where it is after each order, and ends when it is told or its input does.
    const GAME: &str = r#"
if [ "$1" = run ]; then echo '{"ok": true, "data": {"tick": 2, "hash": "h"}}'; exit; fi
echo '{"tick": 0, "paused": false}'
while read -r line; do
    echo "$line" >> orders.txt
    case "$line" in
    *pause*) echo '{"tick": 1, "paused": true}' ;;
    *step*) echo '{"tick": 2, "paused": true}' ;;
    *close*) break ;;
    esac
done
echo closed >> orders.txt
echo '{"ok": true, "data": {"tick": 2, "hash": "h", "saved_ticks": 2, "inputs": "play.json"}}'
"#;

    fn program(folder: &TempDir, name: &str, text: &str) -> PathBuf {
        let path = folder.path().join(name);
        // Another process writes it. A program that a test starts meanwhile would inherit a file that this
        // one has open, and nobody can run a file that is open to be written.
        let mut writer = Command::new("sh");
        writer.args(["-c", r#"printf '#!/bin/sh\n%s' "$1" > "$0""#]).arg(&path).arg(text);
        assert!(writer.status().unwrap().success());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A play of this game, which a pretend `forjia` knows how to open.
    fn start(folder: &TempDir, game: &str) -> Session {
        let game = program(folder, "game", game);
        let text = format!(
            r#"[ "$*" = "engine play" ] && echo '{{"ok": true, "data": {{"folder": "{}",
            "program": "{}", "play": ["play"], "repeat": ["run"]}}}}'"#,
            folder.path().display(),
            game.display()
        );
        Session::start(&program(folder, "forjia", &text), folder.path(), || {})
    }

    fn next(session: &Session) -> Event {
        session.events.recv_timeout(LONG).unwrap()
    }

    fn at(tick: u64, paused: bool) -> Event {
        Event::At(Place { tick, paused, can_point: false })
    }

    fn wait_for(path: &Path, text: &str) {
        let start = Instant::now();
        while !fs::read_to_string(path).unwrap_or_default().contains(text) {
            assert!(start.elapsed() < LONG, "{text} is not in {}", path.display());
            thread::sleep(POLL);
        }
    }

    #[test]
    fn a_play_is_paused_goes_on_tick_by_tick_and_is_saved_and_repeated() {
        let folder = tempfile::tempdir().unwrap();
        let session = start(&folder, GAME);
        assert_eq!(next(&session), at(0, false));
        session.order(Order::Pause);
        assert_eq!(next(&session), at(1, true));
        session.order(Order::Step);
        assert_eq!(next(&session), at(2, true));
        session.order(Order::Resume);
        session.order(Order::Close);
        assert_eq!(next(&session), Event::Checking);
        assert_eq!(next(&session), Event::Over(End::Saved("play.json".into(), Proof::Same)));
        let asked = fs::read_to_string(folder.path().join("orders.txt")).unwrap();
        let orders: Vec<serde_json::Value> =
            asked.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let names: Vec<_> = orders.iter().map(|order| order["order"].as_str().unwrap()).collect();
        assert_eq!(names, ["pause", "step", "resume", "close"]);
    }

    #[test]
    fn what_the_person_points_at_arrives() {
        let folder = tempfile::tempdir().unwrap();
        let line = r#"{"tick": 3, "paused": true, "scene": "a.json", "pointed": []}"#;
        let session = start(&folder, &format!("echo '{line}'\nread -r line"));
        let pointed = Pointed { tick: 3, scene: "a.json".into(), things: Vec::new() };
        assert_eq!(next(&session), Event::Pointed(pointed));
    }

    #[test]
    fn leaving_closes_the_game_which_saves_its_play() {
        let folder = tempfile::tempdir().unwrap();
        let session = start(&folder, GAME);
        assert_eq!(next(&session), at(0, false));
        let closing = session.close();
        closing.wait();
        wait_for(&folder.path().join("orders.txt"), "closed");
    }

    #[test]
    fn a_game_that_does_not_close_is_stopped() {
        let folder = tempfile::tempdir().unwrap();
        let session = start(&folder, "echo '{\"tick\": 0, \"paused\": false}'\nexec sleep 60");
        assert_eq!(next(&session), at(0, false));
        let start = Instant::now();
        session.order(Order::Close);
        assert_eq!(next(&session), Event::Over(End::Failed(Failure::Stuck)));
        assert!(start.elapsed() > TIME_TO_LEAVE && start.elapsed() < LONG);
    }

    #[test]
    fn what_a_game_started_does_not_hold_the_editor() {
        let folder = tempfile::tempdir().unwrap();
        for (rest, is_killed) in [("exec sleep 30", true), ("exit", false)] {
            let place = "echo '{\"tick\": 0, \"paused\": false}'";
            let session = start(&folder, &format!("sleep 30 &\n{place}\n{rest}"));
            assert_eq!(next(&session), at(0, false));
            let start = Instant::now();
            session.close().wait();
            assert!(start.elapsed() < LONG, "{rest}");
            assert_eq!(start.elapsed() > TIME_TO_LEAVE, is_killed, "{rest}");
        }
    }

    #[test]
    fn a_game_that_floods_does_not_fill_the_memory_and_its_end_arrives() {
        let folder = tempfile::tempdir().unwrap();
        let text = r#"
i=0; while [ $i -lt 5000 ]; do echo '{"tick": 1, "paused": false}'; i=$((i+1)); done
echo > flooded.txt
echo '{"ok": false, "summary": "no more"}'"#;
        let session = start(&folder, text);
        wait_for(&folder.path().join("flooded.txt"), "\n");
        thread::sleep(TIME_TO_HEAR / 4);
        let heard: Vec<Event> = session.events.iter().collect();
        assert!(heard.len() <= MAX_WAITING + 1, "{}", heard.len());
        let end = Event::Over(End::Failed(Failure::Told("no more".into())));
        assert_eq!(heard.last(), Some(&end));
    }

    #[test]
    fn a_session_that_is_dropped_closes_a_game_that_does_not_listen() {
        let folder = tempfile::tempdir().unwrap();
        let text = "echo $$ > pid.txt\necho '{\"tick\": 0, \"paused\": false}'\nexec sleep 60";
        let session = start(&folder, text);
        assert_eq!(next(&session), at(0, false));
        let pid = fs::read_to_string(folder.path().join("pid.txt")).unwrap();
        drop(session);
        let start = Instant::now();
        while Command::new("kill").args(["-0", pid.trim()]).status().unwrap().success() {
            assert!(start.elapsed() < LONG);
            thread::sleep(POLL);
        }
    }

    #[test]
    fn a_game_that_goes_away_or_fails_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let over = |text: &str| Event::Over(End::Failed(Failure::Told(text.into())));
        let session = start(&folder, "exit 3");
        assert_eq!(next(&session), over("the game closed without an answer"));
        let session = start(&folder, "echo '{\"ok\": false, \"summary\": \"the rules stopped\"}'");
        assert_eq!(next(&session), over("the rules stopped"));
    }

    #[test]
    fn what_gets_the_game_ready_can_be_cancelled_or_be_missing() {
        let folder = tempfile::tempdir().unwrap();
        let slow = program(&folder, "forjia", "echo > begun.txt\nexec sleep 60");
        let session = Session::start(&slow, folder.path(), || {});
        wait_for(&folder.path().join("begun.txt"), "\n");
        let start = Instant::now();
        session.order(Order::Close);
        assert_eq!(next(&session), Event::Over(End::Cancelled));
        assert!(start.elapsed() < TIME_TO_LEAVE);

        let missing = Path::new("no-such-program-as-this");
        let session = Session::start(missing, folder.path(), || {});
        assert_eq!(next(&session), Event::Over(End::Failed(Failure::NoForjia)));
        let old = program(&folder, "forjia", "exit 2");
        let session = Session::start(&old, folder.path(), || {});
        assert_eq!(next(&session), Event::Over(End::Failed(Failure::OldForjia)));
    }

    #[test]
    fn closing_is_over_only_when_the_game_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let session = start(&folder, &format!("{GAME}\nsleep 1"));
        assert_eq!(next(&session), at(0, false));
        let closing = session.close();
        assert!(!closing.is_over());
        let start = Instant::now();
        while !closing.is_over() {
            assert!(start.elapsed() < LONG);
            thread::sleep(POLL);
        }
        assert!(Session::pretend().0.close().is_over());
    }
}

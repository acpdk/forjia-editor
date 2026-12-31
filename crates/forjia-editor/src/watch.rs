//! Looks at the files of the game from two threads of its own, so the window never waits for them.
//!
//! One reads the files every second. The other asks `forjia` for the stages when something
//! changed. Both end when the [`Watch`] is dropped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime};

use eframe::egui::ColorImage;
use forjia_agent::{Installed, find_installed};
use forjia_board::Board;
use forjia_project::{Flow, FlowError, OpenError, Reader, Snapshot, program_folders, read_flow};
use image::{ImageReader, Limits};

const FILES_EVERY: Duration = Duration::from_secs(1);
/// The stages also depend on files that the board does not show, so they are asked again.
const STAGES_EVERY: Duration = Duration::from_secs(30);
/// Size of a capture on the board, at twice its size so that zooming in shows it sharp.
const PICTURE_SIZE: [u32; 2] = [816, 459];
const LARGEST_PICTURE: u32 = 8_192;
const MAX_PICTURE_BYTES: u64 = 512 * 1024 * 1024;

/// Something new about the game.
pub enum News {
    /// The files of ForjIA changed.
    Game(Box<Snapshot>),
    /// The file of the board is not as it was, so it has to be read.
    Board,
    /// ForjIA checked the stages.
    Stages(Result<Flow, FlowError>),
    /// The agents of this computer changed.
    Agents(Vec<Installed>),
    /// A level has a new picture.
    Picture(String, ColorImage),
}

/// Two threads that look at one game.
pub struct Watch {
    /// What they found, in order.
    pub news: Receiver<News>,
    /// Dropping it ends both threads.
    _alive: Sender<()>,
}

impl Watch {
    /// Opens the game in `root` and starts to look at it. `wake` is called after each news.
    pub fn start(
        root: &Path,
        forjia: PathBuf,
        wake: impl Fn() + Clone + Send + 'static,
    ) -> Result<Self, OpenError> {
        let reader = Reader::open(root)?;
        let (send, news) = mpsc::channel();
        let (alive, end) = mpsc::channel();
        let (changed, on_change) = mpsc::channel();
        let stages_root = root.to_owned();
        let stages = Outbox { send: send.clone(), wake: wake.clone() };
        thread::spawn(move || watch_stages(&forjia, &stages_root, &on_change, &stages));
        let files = Files {
            reader,
            board: Board::of(root),
            last_board: None,
            last_game: None,
            last_agents: None,
            pictures: BTreeMap::new(),
        };
        let outbox = Outbox { send, wake };
        thread::spawn(move || files.watch(&end, &changed, &outbox));
        Ok(Self { news, _alive: alive })
    }
}

struct Outbox<W> {
    send: Sender<News>,
    wake: W,
}

impl<W: Fn()> Outbox<W> {
    /// Whether the window is still there to receive it.
    fn send(&self, news: News) -> bool {
        let is_there = self.send.send(news).is_ok();
        (self.wake)();
        is_there
    }
}

fn watch_stages(forjia: &Path, root: &Path, changed: &Receiver<()>, outbox: &Outbox<impl Fn()>) {
    let mut last = None;
    loop {
        // Several changes while `forjia` was working need only one more answer.
        while changed.try_recv().is_ok() {}
        let stages = read_flow(forjia, root);
        if last.as_ref() != Some(&stages) {
            last = Some(stages.clone());
            if !outbox.send(News::Stages(stages)) {
                return;
            }
        }
        if changed.recv_timeout(STAGES_EVERY) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

struct Files {
    reader: Reader,
    board: Board,
    last_board: Option<Result<forjia_board::BoardFile, String>>,
    last_game: Option<Snapshot>,
    last_agents: Option<Vec<Installed>>,
    /// The capture shown for each level and when it was written.
    pictures: BTreeMap<String, (PathBuf, SystemTime)>,
}

impl Files {
    fn watch(mut self, end: &Receiver<()>, changed: &Sender<()>, outbox: &Outbox<impl Fn()>) {
        loop {
            if !self.look(changed, outbox) {
                return;
            }
            if end.recv_timeout(FILES_EVERY) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    }

    /// Whether the window is still there.
    fn look(&mut self, changed: &Sender<()>, outbox: &Outbox<impl Fn()>) -> bool {
        let board = Some(self.board.read().map_err(|error| error.to_string()));
        if self.last_board != board {
            self.last_board = board;
            if !outbox.send(News::Board) {
                return false;
            }
        }
        let agents = find_installed(&program_folders());
        if self.last_agents.as_ref() != Some(&agents) {
            self.last_agents = Some(agents.clone());
            if !outbox.send(News::Agents(agents)) {
                return false;
            }
        }
        let game = self.reader.read();
        if self.last_game.as_ref() == Some(&game) {
            return true;
        }
        self.last_game = Some(game.clone());
        if changed.send(()).is_err() || !outbox.send(News::Game(Box::new(game.clone()))) {
            return false;
        }
        self.send_pictures(&game, outbox)
    }

    fn send_pictures(&mut self, game: &Snapshot, outbox: &Outbox<impl Fn()>) -> bool {
        for (level, run) in &game.runs {
            let Some(capture) = &run.capture else { continue };
            if self.pictures.get(level) == Some(capture) {
                continue;
            }
            self.pictures.insert(level.clone(), capture.clone());
            // A picture that is half written comes again with another time.
            let Ok(picture) = read_picture(&capture.0) else { continue };
            if !outbox.send(News::Picture(level.clone(), picture)) {
                return false;
            }
        }
        true
    }
}

fn read_picture(path: &Path) -> image::ImageResult<ColorImage> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_PICTURE);
    limits.max_image_height = Some(LARGEST_PICTURE);
    limits.max_alloc = Some(MAX_PICTURE_BYTES);
    reader.limits(limits);
    let [width, height] = PICTURE_SIZE;
    let picture = reader.decode()?.thumbnail(width, height).to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::Receiver;

    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    fn next<T>(news: &Receiver<News>, wanted: impl Fn(News) -> Option<T>) -> T {
        loop {
            if let Some(found) = wanted(news.recv_timeout(LONG).unwrap()) {
                return found;
            }
        }
    }

    #[test]
    fn a_change_made_by_an_agent_arrives_with_its_picture() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        fs::write(root.join("game.yaml"), "game: {name: moss}\nengine: {name: forjia}\n").unwrap();
        let watch = Watch::start(root, "no-such-program-as-this".into(), || {}).unwrap();
        let stages = |news| if let News::Stages(stages) = news { Some(stages) } else { None };
        assert_eq!(next(&watch.news, stages), Err(FlowError::NotInstalled));

        let captures = root.join(".forjia/bot-runs/one/captures");
        fs::create_dir_all(&captures).unwrap();
        image::RgbaImage::new(1_600, 900).save(captures.join("end.png")).unwrap();
        fs::write(root.join(".forjia/plan.json"), r#"{"tasks": [{"id": "a"}]}"#).unwrap();
        let result = root.join(".forjia/bot-runs/one/result.json");
        fs::write(result, r#"{"level": "a", "passed": true}"#).unwrap();
        let picture =
            |news| if let News::Picture(id, image) = news { Some((id, image)) } else { None };
        let (level, image) = next(&watch.news, picture);
        assert_eq!((level.as_str(), image.resolution()), ("a", [816, 459]));

        fs::write(root.join(".forjia/board.json"), r#"{"format": 1, "places": {"a": [1, 2]}}"#)
            .unwrap();
        next(&watch.news, |news| matches!(news, News::Board).then_some(()));
    }

    #[test]
    fn both_threads_end_when_the_game_is_closed() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("game.yaml"), "engine: {name: forjia}\n").unwrap();
        // Each thread keeps a copy of what wakes the window until it ends.
        let window = std::sync::Arc::new(());
        let held = window.clone();
        let wake = move || drop(held.clone());
        let watch = Watch::start(folder.path(), "no-such-program-as-this".into(), wake).unwrap();
        drop(watch);
        let start = std::time::Instant::now();
        while std::sync::Arc::strong_count(&window) > 1 {
            assert!(start.elapsed() < LONG, "a thread is still running");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

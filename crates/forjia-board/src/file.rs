//! `.forjia/board.json`: where the person left each card and what they drew.
//!
//! Only that. What a card says comes from the files of ForjIA, so deleting the board loses no work
//! on the game. An agent may write the file too, so each edit reads it again before it writes.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use emath::Pos2;
use forjia_project::{MAX_FILE_BYTES, read_bounded};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The only format there is. A field can be added to it; changing or removing one needs another.
const FORMAT: u32 = 1;
const FILE: &str = ".forjia/board.json";
/// Strokes a board can hold.
pub const MAX_STROKES: usize = 5_000;
/// Points a stroke can have: about 40 s of drawing without lifting the pencil.
pub const MAX_POINTS: usize = 5_000;
/// Farthest place from the origin, in units of the board.
const FARTHEST: f32 = 1_000_000.0;

/// One line drawn with the pencil.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Stroke {
    /// Places it goes through, as `[x, y]`.
    pub points: Vec<[f32; 2]>,
}

/// What the file holds.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BoardFile {
    format: u32,
    /// Left and top of each card that the person moved, by the id of its task.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    places: BTreeMap<String, [f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    strokes: Vec<Stroke>,
    /// Fields of a newer editor, written back as they were.
    #[serde(flatten)]
    newer: Map<String, Value>,
}

impl Default for BoardFile {
    fn default() -> Self {
        Self { format: FORMAT, places: BTreeMap::new(), strokes: Vec::new(), newer: Map::new() }
    }
}

/// One change to the board.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Leaves a card at a place, or back where the board puts it.
    Move {
        /// Id of its task.
        id: String,
        /// Its left and top.
        to: Option<Pos2>,
    },
    /// Adds a line.
    Draw(Stroke),
    /// Removes the last line equal to this one. Undoing it draws the line over the others.
    Erase(Stroke),
}

/// Why the board could not be read or changed. The file is left as it was.
#[derive(Debug)]
pub enum BoardError {
    /// The file could not be read or written.
    File(io::Error),
    /// The file is not a board, for the reason given here.
    NotABoard(String),
    /// A newer editor wrote it, in this format.
    Newer(u32),
    /// The change goes over a limit of the board.
    TooMuch(&'static str),
}

impl fmt::Display for BoardError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(out, "{FILE}: {error}"),
            Self::NotABoard(why) => write!(out, "{FILE}: {why}"),
            Self::Newer(format) => write!(out, "{FILE}: a newer editor wrote it (format {format})"),
            Self::TooMuch(what) => write!(out, "{FILE}: {what}"),
        }
    }
}

impl std::error::Error for BoardError {}

impl BoardFile {
    /// Where the person left the card of a task.
    #[must_use]
    pub fn place_of(&self, id: &str) -> Option<Pos2> {
        self.places.get(id).map(|&[x, y]| Pos2::new(x, y))
    }

    /// Everything drawn with the pencil, oldest first.
    #[must_use]
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// Makes a change and returns the one that undoes it.
    ///
    /// # Errors
    ///
    /// The change goes over a limit of the board, which stays as it was.
    pub fn apply(&mut self, edit: Edit) -> Result<Edit, BoardError> {
        match edit {
            Edit::Move { id, to } => {
                let place = to.map(|to| [to.x, to.y]);
                if place.is_some_and(|place| !is_on_the_board(place)) {
                    return Err(BoardError::TooMuch("the place is too far"));
                }
                let before = match place {
                    Some(place) => self.places.insert(id.clone(), place),
                    None => self.places.remove(&id),
                };
                Ok(Edit::Move { id, to: before.map(|[x, y]| Pos2::new(x, y)) })
            }
            Edit::Draw(stroke) => {
                if self.strokes.len() >= MAX_STROKES {
                    return Err(BoardError::TooMuch("the board has no room for more strokes"));
                }
                check_stroke(&stroke).map_err(BoardError::TooMuch)?;
                self.strokes.push(stroke.clone());
                Ok(Edit::Erase(stroke))
            }
            Edit::Erase(stroke) => {
                if let Some(index) = self.strokes.iter().rposition(|known| *known == stroke) {
                    self.strokes.remove(index);
                }
                Ok(Edit::Draw(stroke))
            }
        }
    }

    fn parse(text: &str) -> Result<Self, BoardError> {
        #[derive(Deserialize)]
        struct Header {
            format: u32,
        }
        let not_a_board = |error: serde_json::Error| BoardError::NotABoard(error.to_string());
        let header: Header = serde_json::from_str(text).map_err(not_a_board)?;
        if header.format != FORMAT {
            return Err(BoardError::Newer(header.format));
        }
        let file: Self = serde_json::from_str(text).map_err(not_a_board)?;
        if !file.places.values().all(|place| is_on_the_board(*place)) {
            return Err(BoardError::NotABoard("a card is too far".into()));
        }
        if file.strokes.len() > MAX_STROKES {
            return Err(BoardError::NotABoard("it has too many strokes".into()));
        }
        for stroke in &file.strokes {
            check_stroke(stroke).map_err(|why| BoardError::NotABoard(why.into()))?;
        }
        Ok(file)
    }
}

fn is_on_the_board(place: [f32; 2]) -> bool {
    // A number that is not finite fails too.
    place.iter().all(|side| side.abs() <= FARTHEST)
}

fn check_stroke(stroke: &Stroke) -> Result<(), &'static str> {
    if stroke.points.len() > MAX_POINTS {
        return Err("a stroke has too many points");
    }
    if !stroke.points.iter().all(|point| is_on_the_board(*point)) {
        return Err("a stroke goes too far");
    }
    Ok(())
}

/// The board of one game on disk.
#[derive(Clone, Debug)]
pub struct Board {
    path: PathBuf,
}

impl Board {
    /// The board of the game in `root`. The file is made with the first change.
    #[must_use]
    pub fn of(root: &Path) -> Self {
        Self { path: root.join(FILE) }
    }

    /// The board now; an empty one when there is no file.
    ///
    /// # Errors
    ///
    /// The file cannot be read or is not a board of this editor.
    pub fn read(&self) -> Result<BoardFile, BoardError> {
        match read_bounded(&self.path) {
            Ok(text) => BoardFile::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BoardFile::default()),
            Err(error) => Err(BoardError::File(error)),
        }
    }

    /// Changes the board on disk. Returns it as it is now, with the edit that undoes the change.
    ///
    /// # Errors
    ///
    /// The file cannot be read, is not a board of this editor, or cannot be written. In every case
    /// it stays as it was.
    pub fn edit(&self, edit: Edit) -> Result<(BoardFile, Edit), BoardError> {
        let mut file = self.read()?;
        let undo = file.apply(edit)?;
        let text = serde_json::to_vec(&file).map_err(|error| BoardError::File(error.into()))?;
        if text.len() as u64 > MAX_FILE_BYTES {
            // It could be written, but never read again.
            return Err(BoardError::TooMuch("the board has no room for more"));
        }
        self.write(&text).map_err(BoardError::File)?;
        Ok((file, undo))
    }

    /// Writes a new file and then puts it in the place of the old one in one step, so a computer
    /// that stops in the middle keeps the old board.
    fn write(&self, text: &[u8]) -> io::Result<()> {
        let folder = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        // `.tmp` is what the `.gitignore` of ForjIA leaves out.
        let mut new =
            tempfile::Builder::new().prefix("board-").suffix(".tmp").tempfile_in(folder)?;
        new.write_all(text)?;
        new.as_file().sync_all()?;
        new.persist(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn stroke(length: usize) -> Stroke {
        Stroke { points: vec![[1.5, -2.0]; length] }
    }

    fn move_to(id: &str, x: f32) -> Edit {
        Edit::Move { id: id.into(), to: Some(Pos2::new(x, 0.0)) }
    }

    fn game() -> (TempDir, Board) {
        let folder = tempfile::tempdir().unwrap();
        let board = Board::of(folder.path());
        (folder, board)
    }

    fn write(board: &Board, text: &str) {
        fs::create_dir_all(board.path.parent().unwrap()).unwrap();
        fs::write(&board.path, text).unwrap();
    }

    #[test]
    fn what_the_person_left_is_there_after_closing() {
        let (folder, board) = game();
        board.edit(move_to("level-01", 40.0)).unwrap();
        board.edit(Edit::Draw(stroke(3))).unwrap();
        let file = Board::of(folder.path()).read().unwrap();
        assert_eq!(file.place_of("level-01"), Some(Pos2::new(40.0, 0.0)));
        assert_eq!(file.strokes(), [stroke(3)]);
        let left: Vec<_> = fs::read_dir(folder.path().join(".forjia")).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file stays");
    }

    #[test]
    fn every_edit_can_be_undone_and_done_again() {
        let mut file = BoardFile::default();
        file.apply(move_to("a", 1.0)).unwrap();
        file.apply(Edit::Draw(stroke(2))).unwrap();
        let edits = [
            move_to("a", 2.0),
            move_to("b", 3.0),
            Edit::Move { id: "a".into(), to: None },
            Edit::Draw(stroke(4)),
            Edit::Erase(stroke(4)),
        ];
        for edit in edits {
            let before = file.clone();
            let undo = file.apply(edit.clone()).unwrap();
            let after = file.clone();
            assert_ne!(before, after);
            let redo = file.apply(undo).unwrap();
            assert_eq!(file, before, "{edit:?}");
            file.apply(redo).unwrap();
            assert_eq!(file, after, "{edit:?}");
        }
    }

    #[test]
    fn an_edit_keeps_what_an_agent_wrote_meanwhile() {
        let (_folder, board) = game();
        let undo = board.edit(move_to("a", 1.0)).unwrap().1;
        write(
            &board,
            r#"{"format": 1, "places": {"a": [1, 0], "b": [5, 5]}, "notes": [{"x": 1}]}"#,
        );
        let (file, _) = board.edit(undo).unwrap();
        assert_eq!((file.place_of("a"), file.place_of("b")), (None, Some(Pos2::new(5.0, 5.0))));
        assert!(fs::read_to_string(&board.path).unwrap().contains(r#""notes":[{"x":1}]"#));
    }

    #[test]
    fn a_file_that_is_no_board_or_is_newer_is_never_written_over() {
        for text in [
            "",
            "{",
            "[1]",
            r#"{"format": 2, "places": 7}"#,
            r#"{"places": {}}"#,
            r#"{"format": 1, "places": {"a": [1e30, 0]}}"#,
            r#"{"format": 1, "strokes": [{"points": [[1]]}]}"#,
        ] {
            let (_folder, board) = game();
            write(&board, text);
            assert!(board.read().is_err(), "{text}");
            assert!(board.edit(move_to("a", 1.0)).is_err(), "{text}");
            assert_eq!(fs::read_to_string(&board.path).unwrap(), text);
        }
        let (_folder, board) = game();
        fs::create_dir_all(&board.path).unwrap();
        assert!(matches!(board.read(), Err(BoardError::File(_))));
        assert!(BoardError::Newer(2).to_string().contains("format 2"));
        assert!(BoardError::TooMuch("too far").to_string().contains("too far"));
        assert!(matches!(BoardFile::parse(r#"{"format": 2}"#), Err(BoardError::Newer(2))));
    }

    #[test]
    fn a_board_never_grows_into_a_file_that_cannot_be_read() {
        let (_folder, board) = game();
        let with_notes = |length: usize| {
            write(&board, &format!(r#"{{"format": 1, "notes": "{}"}}"#, "x".repeat(length)));
            board.edit(move_to("a", 1.0))
        };
        with_notes(0).unwrap();
        let rest = fs::metadata(&board.path).unwrap().len();
        let room = usize::try_from(MAX_FILE_BYTES - rest).unwrap();
        assert!(matches!(with_notes(room + 1), Err(BoardError::TooMuch(_))));
        with_notes(room).unwrap();
        assert_eq!(fs::metadata(&board.path).unwrap().len(), MAX_FILE_BYTES);
        assert!(board.read().is_ok());
    }

    #[test]
    fn a_board_over_its_limits_is_refused_and_one_at_them_is_not() {
        let mut file = BoardFile::default();
        file.apply(Edit::Draw(stroke(MAX_POINTS))).unwrap();
        assert!(file.apply(Edit::Draw(stroke(MAX_POINTS + 1))).is_err());
        assert!(file.apply(move_to("a", FARTHEST)).is_ok());
        for far in [FARTHEST * 2.0, f32::NAN, f32::INFINITY] {
            assert!(file.apply(move_to("a", far)).is_err(), "{far}");
        }
        file.strokes = vec![stroke(1); MAX_STROKES];
        assert!(file.apply(Edit::Draw(stroke(1))).is_err());
        assert!(BoardFile::parse(&serde_json::to_string(&file).unwrap()).is_ok());
        file.strokes.push(stroke(1));
        let text = serde_json::to_string(&file).unwrap();
        assert!(BoardFile::parse(&text).is_err());
    }
}

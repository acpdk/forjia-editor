//! The agents that are on this computer.

use std::env;
use std::path::{Path, PathBuf};

/// An agent that the editor knows how to start.
struct Known {
    name: &'static str,
    program: &'static str,
    arguments: &'static [&'static str],
    /// What makes it ask before it changes something, for those that do not by default.
    environment: &'static [(&'static str, &'static str)],
}

const KNOWN: [Known; 6] = [
    Known { name: "Claude Agent", program: "claude-agent-acp", arguments: &[], environment: &[] },
    Known { name: "Codex", program: "codex-acp", arguments: &[], environment: &[] },
    Known { name: "Copilot", program: "copilot", arguments: &["--acp"], environment: &[] },
    Known { name: "Gemini CLI", program: "gemini", arguments: &["--acp"], environment: &[] },
    Known {
        name: "goose",
        program: "goose",
        arguments: &["acp"],
        environment: &[("GOOSE_MODE", "approve")],
    },
    Known {
        name: "OpenCode",
        program: "opencode",
        arguments: &["acp"],
        environment: &[("OPENCODE_PERMISSION", r#"{"edit":"ask","bash":"ask"}"#)],
    },
];

/// Folders where installers put programs and that a window started from the desktop may not know.
const HOME_FOLDERS: [&str; 6] = [
    ".local/bin",
    ".npm-global/bin",
    ".opencode/bin",
    ".bun/bin",
    ".cargo/bin",
    "AppData/Roaming/npm",
];
const SYSTEM_FOLDERS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// An agent that can be started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// Its name for a person.
    pub name: String,
    /// The program.
    pub program: PathBuf,
    /// Its arguments.
    pub arguments: Vec<String>,
    /// Variables it needs, by name.
    pub environment: Vec<(String, String)>,
}

/// The names of the agents that the editor knows.
pub fn known_names() -> impl Iterator<Item = &'static str> {
    KNOWN.iter().map(|known| known.name)
}

/// The agents of this computer that the editor knows, by name.
pub fn find_installed() -> Vec<Installed> {
    let mut folders: Vec<PathBuf> =
        env::var_os("PATH").map(|path| env::split_paths(&path).collect()).unwrap_or_default();
    folders
        .extend(env::home_dir().iter().flat_map(|home| HOME_FOLDERS.map(|name| home.join(name))));
    if cfg!(unix) {
        folders.extend(SYSTEM_FOLDERS.map(PathBuf::from));
    }
    find_in(&folders)
}

fn find_in(folders: &[PathBuf]) -> Vec<Installed> {
    KNOWN
        .iter()
        .filter_map(|known| {
            let program = folders.iter().find_map(|folder| program_in(folder, known.program))?;
            let own = |text: &&str| (*text).to_owned();
            Some(Installed {
                name: known.name.to_owned(),
                program,
                arguments: known.arguments.iter().map(own).collect(),
                environment: known.environment.iter().map(|(k, v)| (own(k), own(v))).collect(),
            })
        })
        .collect()
}

/// A program in a folder. A relative folder of the `PATH` is left out: it would be looked for in
/// the folder of the game, where anyone could have left a program.
fn program_in(folder: &Path, name: &str) -> Option<PathBuf> {
    if !folder.is_absolute() {
        return None;
    }
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    endings
        .iter()
        .map(|ending| folder.join(format!("{name}{ending}")))
        .find(|path| is_program(path))
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    path.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn finds_the_first_program_and_only_in_whole_paths() {
        let folder = tempfile::tempdir().unwrap();
        let [empty, first, second] =
            ["empty", "first", "second"].map(|name| folder.path().join(name));
        let ending = if cfg!(windows) { ".cmd" } else { "" };
        for place in [&empty, &first, &second] {
            fs::create_dir(place).unwrap();
        }
        for place in [&first, &second] {
            let program = place.join(format!("goose{ending}"));
            fs::write(&program, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        fs::write(empty.join("notes.txt"), "").unwrap();
        let found = find_in(&[PathBuf::from("."), empty.clone(), first.clone(), second]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].program, first.join(format!("goose{ending}")));
        assert_eq!(found[0].environment, [("GOOSE_MODE".to_owned(), "approve".to_owned())]);
        assert_eq!(find_in(&[empty]), []);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_run_is_no_agent() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("goose"), "").unwrap();
        assert_eq!(find_in(&[folder.path().to_owned()]), []);
    }
}

//! Where the programs that the editor starts are.

use std::env;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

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

/// The folders with programs of this computer: those of the `PATH` and the usual ones.
pub fn program_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> =
        env::var_os("PATH").map(|path| env::split_paths(&path).collect()).unwrap_or_default();
    folders
        .extend(env::home_dir().iter().flat_map(|home| HOME_FOLDERS.map(|name| home.join(name))));
    if cfg!(unix) {
        folders.extend(SYSTEM_FOLDERS.map(PathBuf::from));
    }
    folders
}

/// The first program with this name. A relative folder of the `PATH` is left out: it would be
/// looked for in the folder of a game, where anyone could have left a program.
pub fn find_program(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    folders
        .iter()
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| endings.iter().map(move |ending| folder.join(format!("{name}{ending}"))))
        .find(|path| is_program(path))
}

fn is_program(path: &Path) -> bool {
    let Ok(file) = path.metadata() else { return false };
    #[cfg(unix)]
    if file.permissions().mode() & 0o111 == 0 {
        return false;
    }
    file.is_file()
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
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let folders = [empty.clone(), first.clone(), second];
        assert_eq!(find_program(&folders, "goose"), Some(first.join(format!("goose{ending}"))));
        assert_eq!(find_program(&[empty], "goose"), None);
    }

    #[test]
    fn programs_are_looked_for_in_the_path_and_where_installers_put_them() {
        let folders = program_folders();
        let path = env::var_os("PATH").unwrap();
        assert!(env::split_paths(&path).all(|folder| folders.contains(&folder)));
        assert!(folders.contains(&env::home_dir().unwrap().join(".local/bin")));
    }

    #[cfg(unix)]
    #[test]
    fn a_relative_folder_is_not_looked_at_and_a_file_that_cannot_run_is_no_program() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("goose"), "").unwrap();
        assert_eq!(find_program(&[folder.path().to_owned()], "goose"), None);
        fs::create_dir(folder.path().join("codex")).unwrap();
        assert_eq!(find_program(&[folder.path().to_owned()], "codex"), None);
        // `sh` is in this folder, told from the one where the test runs.
        let up = "../".repeat(env::current_dir().unwrap().components().count());
        assert!(Path::new(&up).join("bin/sh").exists());
        assert_eq!(find_program(&[Path::new(&up).join("bin")], "sh"), None);
        assert!(find_program(&["/bin".into()], "sh").is_some());
    }
}

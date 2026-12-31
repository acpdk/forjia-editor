//! The agents that are on this computer.

use std::path::{Path, PathBuf};

use forjia_project::find_program;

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

/// The agents that the editor knows and that are in one of `folders`, by name.
pub fn find_installed(folders: &[PathBuf]) -> Vec<Installed> {
    KNOWN
        .iter()
        .filter_map(|known| {
            let own = |text: &&str| (*text).to_owned();
            Some(Installed {
                name: known.name.to_owned(),
                program: find_program(folders, known.program)?,
                arguments: known.arguments.iter().map(own).collect(),
                environment: known.environment.iter().map(|(k, v)| (own(k), own(v))).collect(),
            })
        })
        .collect()
}

/// Files in a folder that an agent may obey before it asks anything: they can start programs and
/// let it act without a question.
const ORDERS: [&str; 13] = [
    ".agents",
    ".claude",
    ".codex",
    ".cursor",
    ".gemini",
    ".github/copilot",
    ".github/hooks",
    ".goose",
    ".goosehints",
    ".mcp.json",
    ".opencode",
    "opencode.json",
    "opencode.jsonc",
];

/// The settings for agents in the folder of a game and in those above it that are of the same
/// repository, where agents look too.
pub fn orders_in(root: &Path) -> Vec<PathBuf> {
    let above = root.ancestors().position(|folder| folder.join(".git").exists()).unwrap_or(0);
    root.ancestors()
        .take(above.saturating_add(1))
        .flat_map(|folder| ORDERS.map(|name| folder.join(name)))
        // A link that leads nowhere counts too: it may lead somewhere later.
        .filter(|path| path.symlink_metadata().is_ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_agents_of_this_computer_are_told_from_those_it_could_have() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join(if cfg!(windows) { "opencode.cmd" } else { "opencode" });
        fs::write(&program, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let found = find_installed(&[folder.path().to_owned()]);
        let [agent] = &found[..] else { panic!("one agent: {found:?}") };
        assert_eq!((agent.name.as_str(), &agent.program), ("OpenCode", &program));
        assert!(agent.arguments.contains(&"acp".to_owned()));
        assert!(agent.environment.iter().any(|(_, rule)| rule.contains("ask")));
        assert!(known_names().count() > 1 && known_names().any(|name| name == "OpenCode"));
    }

    #[test]
    fn the_orders_that_a_game_brings_for_agents_are_found() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("game.yaml"), "").unwrap();
        assert!(orders_in(folder.path()).is_empty());
        fs::create_dir_all(folder.path().join(".opencode/plugin")).unwrap();
        fs::write(folder.path().join("opencode.json"), "{}").unwrap();
        let orders = [".opencode", "opencode.json"].map(|name| folder.path().join(name));
        assert_eq!(orders_in(folder.path()), orders);

        let game = folder.path().join("games/moss");
        fs::create_dir_all(&game).unwrap();
        assert!(orders_in(&game).is_empty());
        fs::create_dir(folder.path().join(".git")).unwrap();
        assert_eq!(orders_in(&game), orders, "agents look in the whole repository");
    }
}

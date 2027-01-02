# ForjIA Editor

A desktop program for Windows, Linux and macOS that shows a game while agents make it with
[ForjIA](https://github.com/acpdk/forjia) and
[ForjIA Engine](https://github.com/acpdk/forjia-engine). It works only with that engine.

The game is a board, as in a drawing program. What is not built yet looks drawn by hand, and what is
proven has clean edges and its real picture.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/board-dark.png">
  <img src="docs/board.png" alt="The board of the example game">
</picture>

## Where it is

It is an early base, not a release. Today it:

- opens the folder of a game and shows its levels, tasks and phases, and follows their changes;
- shows the nine stages of the game, as the `forjia` command proves them;
- shows whether the bot proves that each level can be finished, as the `forjia` command says, with
  its last picture;
- lets a person move cards and draw on the board, and keeps both in `.forjia/board.json`;
- starts an agent that is installed (Claude Agent, Codex, Copilot, Gemini CLI, goose or OpenCode),
  asks it for something, shows what it does and waits for the person when it asks;
- lets a small change end when it is done, and goes on with the whole game with a button (both this and
  the proof of each level need a version of ForjIA that knows them);
- plays the game in its own window: pauses it, goes tick by tick, and saves what you played, which it
  repeats to check that it ends the same (the game needs a version of ForjIA Engine with
  `play --orders`);
- lets a person click on something in the paused game, or choose a task of the board, and ask the agent
  for a change about it (the game needs a version of ForjIA Engine that says what is clicked);
- has a light and a dark theme, and speaks English and Spanish.

Most agents have not been tried in depth: see [the roadmap](docs/roadmap.md) and [the known debt](docs/debt.md).

## Run it

It needs [Rust](https://rustup.rs); `rust-toolchain.toml` picks the version. On Ubuntu or Debian, run
`sudo sh scripts/install-linux-packages.sh` first.

```sh
cargo run -- examples/moss-and-key
```

The stages and the Play button need the `forjia` command. Without it the rest works and the window
says what is missing.

| Input | Does |
|---|---|
| `V`, `H`, `P` | Select, move the board, draw |
| Wheel, middle button | Move the board |
| `Ctrl` or `Cmd` and wheel, pinch | Zoom |
| `Ctrl+Z`, `Ctrl+0` | Undo, show the whole board |

## Check it

```sh
sh scripts/ci.sh fast   # format, lint, documentation and tests; needs Linux and a graphics driver
sh scripts/ci.sh full   # tests in an optimized build, and mistakes put on purpose; needs cargo-mutants and cargo-nextest
sh scripts/ci.sh crates # vulnerabilities, licences and unused crates; needs cargo-deny and cargo-machete
```

## What is where

| Folder | Holds |
|---|---|
| `crates/forjia-project` | Reads what ForjIA writes in the folder of a game |
| `crates/forjia-board` | The board without a window: places, strokes and their file |
| `crates/forjia-agent` | Talks with an agent over the Agent Client Protocol |
| `crates/forjia-editor` | The window |
| `examples/moss-and-key` | A small game in the middle of its production, for tests |
| `docs/` | [Architecture](docs/architecture.md), [foundations](docs/FOUNDATIONS.md), [guarantees](docs/guarantees.md), [debt](docs/debt/), [roadmap](docs/roadmap.md), [dependencies](docs/dependencies.md) |

## Licence

[Apache 2.0](LICENSE); keep the [NOTICE](NOTICE). The fonts Inter and Shantell Sans have the SIL Open
Font License, next to each one in `crates/forjia-editor/assets/fonts`.

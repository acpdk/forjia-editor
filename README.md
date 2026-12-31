# ForjIA Editor

A desktop program for Windows, Linux and macOS that shows a game while agents make it with
[ForjIA](https://github.com/acpdk/forjia) and
[ForjIA Engine](https://github.com/acpdk/forjia-engine). It works only with that engine.

The game is a board, as in a drawing program. What is not built yet looks drawn by hand, and what is
proven has clean edges and its real picture.

![The board of the example game](docs/board.png)

## Where it is

It is an early base, not a release. Today it:

- opens the folder of a game and shows its levels, tasks and phases, and follows their changes;
- shows the nine stages of the game, as the `forjia` command proves them;
- shows what the bot did in each level, with its last picture;
- lets a person move cards and draw on the board, and keeps both in `.forjia/board.json`;
- speaks English and Spanish.

It does not talk to agents, run the game or change anything of the game yet: see
[the roadmap](docs/roadmap.md) and [the known debt](docs/debt.md).

## Run it

It needs [Rust](https://rustup.rs); `rust-toolchain.toml` picks the version. On Ubuntu or Debian, run
`sudo sh scripts/install-linux-packages.sh` first.

```sh
cargo run -- examples/moss-and-key
```

The stages need the `forjia` command. Without it the rest works and the window says what is missing.

| Input | Does |
|---|---|
| `V`, `H`, `P` | Select, move the board, draw |
| Wheel, middle button | Move the board |
| `Ctrl` or `Cmd` and wheel, pinch | Zoom |
| `Ctrl+Z`, `Ctrl+0` | Undo, show the whole board |

## Check it

```sh
sh scripts/ci.sh fast   # format, lint, documentation and tests; needs Linux and a graphics driver
sh scripts/ci.sh crates # vulnerabilities, licences and unused crates; needs cargo-deny and cargo-machete
```

## What is where

| Folder | Holds |
|---|---|
| `crates/forjia-project` | Reads what ForjIA writes in the folder of a game |
| `crates/forjia-board` | The board without a window: places, strokes and their file |
| `crates/forjia-editor` | The window |
| `examples/moss-and-key` | A small game in the middle of its production, for tests |
| `docs/` | [Architecture](docs/architecture.md), [foundations](docs/FOUNDATIONS.md), [guarantees](docs/guarantees.md), [debt](docs/debt.md), [roadmap](docs/roadmap.md), [dependencies](docs/dependencies.md) |

## Licence

[Apache 2.0](LICENSE); keep the [NOTICE](NOTICE). The fonts Inter and Shantell Sans have the SIL Open
Font License, next to each one in `crates/forjia-editor/assets/fonts`.

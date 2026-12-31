# Architecture

## Programs

The editor is one program that watches a folder. Agents, `forjia` and the game are other programs,
so when one of them fails the editor stays open.

| Program | How the editor uses it | State |
|---|---|---|
| Files of the game | Read every second; only `.forjia/board.json` is written | Done |
| `forjia` | `forjia flow status --all`, whose answer is JSON | Done |
| An agent | Agent Client Protocol over the input and output of its process | Done |
| The game | Its own process, which sends pictures and takes orders | 0.1, needs changes in ForjIA Engine |

The game cannot share the graphics device of the editor either: egui 0.38 uses wgpu 30 and
ForjIA Engine uses wgpu 31.

## Crates

`forjia-editor` → `forjia-board` → `forjia-project`, and `forjia-editor` → `forjia-agent`. Those
below the window have no graphics, so their rules are tested without a screen.

| Threads of `forjia-editor` | Does |
|---|---|
| Window | Draws, answers to the person and writes the board |
| Files | Reads the game every second and decodes new pictures |
| Stages | Asks `forjia` after each change, and every 30 s |
| Agent | Holds the conversation with an agent, while one is open |

The threads send `News` through a channel and wake the window, which sleeps when nothing changes.
Dropping the `Watch` of a game ends both.

## Agents

`installed.rs` lists the agents that the editor knows and how each starts. They are looked for in the
`PATH` and in the folders where installers leave them. Each uses its own account and settings, except
that those which would change files without asking are told to ask. `session.rs` speaks the protocol,
`wire.rs` takes out of it what a person needs and `conversation.rs` keeps it, with limits. A question
of the agent waits until the person answers; closing the conversation ends the agent.

## The board file

`.forjia/board.json` has `format`, `places` (task id to `[x, y]`) and `strokes` (lists of `[x, y]`).
It holds only what the person did on the board. Deleting it loses no work on the game. Fields that
the editor does not know are written back as they were, and a file with another `format` is not
touched.

## Decisions

| Decision | Reason |
|---|---|
| egui for the window | Pure Rust, the same on the three systems, with accessibility through AccessKit; the board needs its own drawing in any toolkit |
| Files are read again instead of watched by the system | A game has few files to look at, and it works the same on every system and on network folders |
| The theme of the system, or the one chosen in the View menu | eframe keeps it with the size of the window, in the folder of the user for the editor |
| Text in the window comes from `texts.rs` | A text missing in one language does not compile |

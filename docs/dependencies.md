# Dependencies

Versions are pinned in `Cargo.lock`. `.cargo/config.toml` leaves out releases younger than 7 days.
`deny.toml` lists the licences allowed.

| Crate | Used for |
|---|---|
| eframe | The window and its widgets: egui, on wgpu |
| emath | Points and rectangles of the board, the same ones as egui |
| serde, serde_json | Read the files of ForjIA and write the board |
| serde-saphyr | Read `game.yaml`, with limits against files that grow when they are read |
| tempfile | Replace the board file in one step; folders of the tests |
| image | Read the pictures of the bot, with limits on their size |
| agent-client-protocol | The protocol of the agents and their processes: the official library |
| futures | Wait for an agent and for the person at the same time |
| async-io | Give an agent a time to leave; the library of the protocol brings it already |
| rfd | The window of each system to choose a folder |
| sys-locale | The language of the system |
| clap | Command line |
| egui_kittest | Only in tests: a pretend person who uses the window |

Written here: the lines that look drawn by hand (60 lines), because no crate for it is widely used.

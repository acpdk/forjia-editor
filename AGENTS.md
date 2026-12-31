# Working on ForjIA Editor

- **No personal data**: no names, emails, user names, machine names, home paths or keys in code,
  docs, tests or commits, except the `Signed-off-by` line.
- **English only** in the repository. The texts of the window are in `texts.rs`, in every language.
- **Before a PR**: `sh scripts/ci.sh fast` passes. If `ci-platforms` fails on `main`, revert first.
- **The files of the game are the truth.** The editor keeps no copy of what ForjIA knows, and never
  decides that a stage or a task has passed: it asks ForjIA.
- **One direction**: `forjia-editor` uses `forjia-agent` and `forjia-board`, which uses
  `forjia-project`. Only
  `forjia-editor` knows about windows. No `unsafe` anywhere.
- **The window never waits**: files, programs and pictures are read in the threads of `watch.rs`.
- **Every write to the folder of a game** reads the file again, changes one thing and replaces it in
  one step. A file that cannot be read is never written over.
- **The person decides**: no question of an agent is ever answered for them.
- **Do not show what does not work.** A button exists only when it does what it says.
- **Formats only grow**: a new field is optional; changing or removing one needs a new `format`.
- New debt goes in `docs/debt.md`; a new promise goes in `docs/guarantees.md` with its test.
- A pull request has one goal, of about 400 changed lines or fewer without tests and data.

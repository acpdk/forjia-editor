# Working on ForjIA Editor

- **No personal data**: no names, emails, user names, machine names, home paths or keys in code,
  docs, tests or commits, except the `Signed-off-by` line.
- **English only** in the repository. The texts of the window are in `texts.rs`, in every language.
- **Before a PR**: `sh scripts/ci.sh fast` passes; `sh scripts/ci.sh full` when you touch a rule below
  the window or a build profile. Windows and macOS run after the merge: if `ci-platforms` fails on
  `main`, revert first.
- **The files of the game are the truth.** The editor keeps no copy of what ForjIA knows, and never
  decides that a stage or a task has passed: it asks ForjIA.
- **One direction**: `forjia-editor` uses `forjia-agent` and `forjia-board`, which uses
  `forjia-project`. Only `forjia-editor` knows about windows. No `unsafe` anywhere.
- **The window never waits**: files, programs and pictures are read in the threads of `watch.rs`.
- **Every write to the folder of a game** reads the file again, changes one thing and replaces it in
  one step. A file that cannot be read is never written over.
- **The person decides**: no question of an agent is ever answered for them.
- **Do not show what does not work.** A button exists only when it does what it says.
- **Formats only grow**: a new field is optional; changing or removing one needs a new `format`.
- **A pull request** has one goal, fills in the template, and at least one of its commits carries the
  `Signed-off-by` line of the maintainer ([CONTRIBUTING.md](CONTRIBUTING.md)); `ci-fast` checks it.
- **At most two open pull requests for each agent**, of about 400 changed lines or fewer without tests
  and data: finish one before opening another.
- New debt goes in its own file in `docs/debt/`; a new promise goes in `docs/guarantees.md` with its
  test.

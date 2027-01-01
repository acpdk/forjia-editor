# Foundations

## What every change to ForjIA Editor keeps, in order

1. **The work is safe.** The editor never damages or hides the files of a game.
2. **It says the truth.** What the window shows as done has been proven by ForjIA.
3. **It feels immediate.** Nothing that a person does waits for a file, a program or an agent.
4. **It is small and calm.** Only what helps to decide is on the screen.

A clash is won by the one that comes first, and the pull request says so.
The promises are in [guarantees.md](guarantees.md); what is incomplete, in [debt.md](debt.md).

## Security model

| Input | Threat | Defence |
|---|---|---|
| Files of a game | A damaged or hostile file stops the program or fills the memory | At most 16 MB for each text and 512 MB for each decoded picture; a mistake is shown and the last good state stays |
| `.forjia/board.json` | The same, or losing what a newer editor wrote | Limits on strokes, points and places; a file that is not understood is never written over |
| The `forjia` command | It hangs or fails | It runs apart and its answer has a limit. Asking for the stages is stopped after two minutes; getting a game ready, which can compile for longer, when the person cancels it |
| An agent | It does something that the person did not see or want | Its questions wait for the person, shown whole and without hidden letters; it works in the folder of the game, but the editor is no sandbox: what it may do without asking is decided by its own settings (U9) |
| The code of a game | It does something that the person does not want | It is built and run only when the person presses Play, with their account and no sandbox, like any program that they start: play only a game that you trust |
| A game being played | It hangs, fails or writes without end | It is another process; its lines, and those that wait to be read, have a limit, and one that does not close in five seconds is killed |
| The names in a game | They tell the agent something as if the person had said it | Each one goes in its own line, cut and without hidden letters, and all that is sent is over the request before the person sends it |
| The folder of a game | It brings settings that let an agent act without asking, or that start programs | The editor names those that it knows and asks before it starts the agent (U11) |
| The `PATH` | A program left in the folder of the game runs as an agent | Only whole paths are looked at, and an agent starts only when the person chooses it |
| Dependencies | A malicious or withdrawn release | Exact versions in `Cargo.lock`, none younger than 7 days, each with its reason in [dependencies.md](dependencies.md) |

Opening a game runs only `forjia`, never a program from the folder of the game; pressing Play does. The editor opens no
network connection and collects nothing; an agent has its own connections. There is no `unsafe` code
in it. A model that had not written the code audited how a person approves what an agent asks, how
agents are closed, and how a game is opened, directed and repeated. There has been no external security audit.

## What checks what

| Check | Where | Covers |
|---|---|---|
| Sign-off | `ci-fast` | A person answers for each pull request |
| `scripts/check_repository.py` | `ci-fast` | Every guarantee names a test, every debt row named exists, no code file over 1,500 lines, no hidden characters |
| Tests in an optimized build, and `cargo mutants` on the lines that change below the window | `ci-full`; by hand, on every line that a branch changes | The same behaviour in what people run; a line without a test that notices its mistakes |
| `cargo mutants` on all that is below the window | `ci-full`, every night | The same, for the code that was already there |
| `.github/scripts/contribution-gate.mjs` | `contribution-gate`, every 15 minutes | Closes a pull request from outside that misses the minimum of [CONTRIBUTING.md](../CONTRIBUTING.md) |
| `.github/scripts/settings.mjs` | `settings`, every day | The settings of the repository on GitHub are those that its files rely on |
| OpenSSF Scorecard | `scorecard`, on `main` and every week | The practices against attacks through dependencies and CI |
| `cargo deny`, `cargo machete`, `scripts/check_crates.py` | `ci-fast` | Vulnerabilities, licences, unused, too new and outdated crates |
| `rustfmt`, `clippy` and `rustdoc`, with warnings as errors | `ci-fast` | Format, unchecked arithmetic and indexing, ignored errors, documentation |
| Tests, some of them with a pretend person who uses the window, and one that draws it | `ci-fast` | Behaviour on Linux |
| The same tests, except the one that draws | `ci-platforms` | Windows and macOS |

# Architecture

## Programs

The editor is one program that watches a folder. Agents, `forjia` and the game are other programs,
so when one of them fails the editor stays open.

| Program | How the editor uses it | State |
|---|---|---|
| Files of the game | Read every second; only `.forjia/board.json` is written | Done |
| `forjia` | `forjia flow status --all`, whose answer is JSON | Done |
| An agent | Agent Client Protocol over the input and output of its process | Done |
| The game | `forjia engine play` gets it ready and says how it is opened; then it takes orders as JSON in its input and says where it is in its output | Done |
| Pictures of the game inside the editor | The game would send them | 0.1, needs changes in ForjIA Engine |

The game cannot share the graphics device of the editor either: egui 0.38 uses wgpu 30 and
ForjIA Engine uses wgpu 31.

## Crates

`forjia-editor` → `forjia-board` → `forjia-project`, `forjia-editor` → `forjia-play` →
`forjia-project`, and `forjia-editor` → `forjia-agent`. Those below the window have no graphics, so
their rules are tested without a screen.

| Threads of `forjia-editor` | Does |
|---|---|
| Window | Draws, answers to the person and writes the board |
| Files | Reads the game every second and decodes new pictures |
| Stages | Asks `forjia` after each change, and every 30 s |
| Agent | Holds the conversation with an agent, while one is open |
| Play | Gets the game ready, waits until it closes and repeats what was played. Two more read and write what it says and is told |

The threads send `News` through a channel and wake the window, which sleeps when nothing changes.
Dropping the `Watch` of a game ends both.

## Agents

`installed.rs` lists the agents that the editor knows and how each starts. They are looked for in the
`PATH` and in the folders where installers leave them. Each uses its own account and settings, except
that those which would change files without asking are told to ask. The settings that a game brings
can undo that, or start programs, so the editor names them and asks the person before it starts the
agent.

`session.rs` speaks the protocol, `wire.rs` takes out of it what a person needs and
`conversation.rs` keeps it, with limits. A question of the agent waits until the person answers;
closing the conversation ends the agent, which has three seconds to leave before it is killed. The
window waits for every agent that it closed before it ends.

An agent may try to get a yes to something that the person has not read. So a question shows its title
and all that the tool was given, nothing runs past the side of the window, and it can be allowed only
once its end was in sight. The buttons of each question do nothing for the first moment, so a second
click never answers the next one.

Each agent starts with `FORJIA_ONE_REQUEST=1`. With it, ForjIA lets the agent end when a small change is
done, instead of holding it until the whole game is. To go on with the game there is a button, which
sends `Continue the ForjIA run.`: ForjIA knows those words, so they are the same in every language. It is
there only while a stage is missing in a game that ForjIA holds the agent to (not in a guided one, where
the agent waits at each step), and what the person was writing stays for their next request.

## Levels

`data.levels` of `forjia flow status` has ForjIA's verdict of each level, the same with which it proves the
stage. The files of the plays give only the last picture and when to ask again: the newest play may be of a
bot that only tries things, and losing one proves nothing. Without a verdict, because ForjIA is older or a
file cannot be read now, a level shows only the state of its task; the second is told in the bar below.

## Playing

ForjIA decides how a game is built, checked and opened, and the game itself writes the play, in
`.forjia/plays/`. The editor only passes on what the person wants, so a game that changes its format
needs nothing new here. The game runs in its own window, because the editor and the engine cannot
share the graphics device.

When the game closes, the editor runs it again from the file, without a window, and compares the
last tick and the hash of the world. Only when both are equal does it say that the play repeats the
same. Nobody has to wait for that: playing again or closing the editor stops it.

A game that the editor closes ends its input, saves the play and leaves. One that does not in five
seconds is killed, and its play is lost.

## Pointing

A click on the paused game is answered by the game, which knows what is there: the file of the level, the
tick, and the entities under the pointer, what is seen first before the others. The editor shows the first
one over the request, where the person can choose another or remove it. A task of the board gets there with
a button of its page.

What was pointed at goes with the next request and no other, as lines after the words of the person, who
sees all of them over the request before sending it. Only a paused game can point, so that one that goes on
does not change what the person is asking about. The names come from the game, so each one is cut, put in one line and
shown without hidden letters. A game whose engine does not say its scene cannot be pointed at, and the
window does not offer it.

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

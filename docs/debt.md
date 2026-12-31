# Known debt

What is promised or expected and incomplete.

| Id | What | Why | Severity | Removed in |
|---|---|---|---|---|
| U1 | Nobody has used the window on a real Windows or macOS computer | Only Linux with a software graphics driver was at hand | High | 0.1 |
| U2 | The plan of ForjIA is in English, so names and criteria of tasks are too, in any language of the window | They come from the files of the game | Low | After 0.1 |
| U3 | A process that a stopped `forjia` started can go on for a while | Only the program itself is stopped, not its children | Low | 0.1 |
| U4 | The board writes its file in the thread of the window, so a slow disk is noticed at the end of a gesture | The next picture must show what was saved | Medium | 0.1 |
| U5 | There is no fuzzing of the files that the editor reads, nor tests that cut the power while it writes | The formats are still changing | Medium | 0.1 |
| U6 | Only OpenCode has done a whole request in the editor, with a pretend model. Claude Agent, Codex, Copilot and Gemini CLI have only said hello, and goose has not been started | They need an account | High | 0.1 |
| U7 | On Windows, closing an agent that was installed with npm may leave its program running if it does not notice that its input ended | Only the first process is stopped there | Medium | 0.1 |
| U8 | A single message of an agent has no limit until it has been read, and neither do the messages of one that writes faster than they are read, so it can fill the memory until it is closed | The library of the protocol has none | Medium | 0.1 |
| U9 | Whether an agent asks before it acts depends on its own settings; the editor only changes those of goose and OpenCode | The protocol has no way to demand it | High | 0.1 |
| U10 | The model, the plan and the thoughts of an agent are not shown, and a conversation is lost when it is closed | The first version is only the base | Medium | 0.1 |
| U11 | A game can bring settings with which an agent acts without asking. The editor names those that it knows and asks before it starts the agent, but it does not know them all, nor looks above the repository of the game | Each agent has its own, and no agent offers a way to ignore them all | High | 0.1 |
| U12 | A program that leaves the group of its agent goes on after the agent is closed | Only the group is stopped | Low | 0.1 |
| U13 | Letters that Inter does not have, such as Chinese or emoji, are shown as their code in what is asked, and as a square in the conversation | A font with all of them weighs more than the editor | Medium | After 0.1 |

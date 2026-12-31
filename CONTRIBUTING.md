# Contributing

ForjIA Editor is a personal project built with LLMs. The most useful contributions are reports of
what fails on a real computer, above all Windows and macOS, and criticism of the design. Discuss a
change in an issue before writing it: it must fit [the architecture](docs/architecture.md) and
[the roadmap](docs/roadmap.md).

## Before opening a pull request

```sh
sh scripts/ci.sh fast   # format, lint, documentation and tests
sh scripts/ci.sh crates # vulnerabilities, licences and unused crates; needs cargo-deny and cargo-machete
```

Follow the rules in [AGENTS.md](AGENTS.md) and [docs/FOUNDATIONS.md](docs/FOUNDATIONS.md):

- One goal per pull request, kept small, with its tests and its own documentation updated.
- Clear names, short functions and a simple structure. Comments only for documentation and for a
  reason that is not evident.
- No new limit, shortcut or temporary code without its row in [the known debt](docs/debt.md).
- Propose a new crate in an issue first: what it does and why no crate already used does it.
- No private details of any machine or person.

Titles follow [Conventional Commits](https://www.conventionalcommits.org). Pull requests are
squash-merged.

## A person signs off

Using an LLM is expected; say in the description which parts it wrote. A person answers for the code:
they have read it, understand it and may submit it under the project's licence. They state it with the
[Developer Certificate of Origin](https://developercertificate.org/), a `Signed-off-by` line that
`git commit -s` adds. The sign-off of a bot or a coding assistant does not count.

By contributing you agree that your work is released under the
[Apache License, Version 2.0](LICENSE).

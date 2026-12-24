# Changelog

What changes for whoever writes a program, builds one or reads what the tools say. The form is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the numbers are [semantic versions](https://semver.org/spec/v2.0.0.html). The notes of a release are its section here.

## [1.0.0] - unreleased

The first release of a programming language for AI authors: write rules, tests and laws, see what breaks them before anything is built, and let the compiler print the software. [What runs](https://github.com/developerz-ai/spec-lang/blob/main/docs/idea/README.md#what-runs) says it form by form, each with the program that shows it. What 1.x promises begins with this version.

### Added

- **The language**: types with claims, functions, rules that are atomic, state, tests, laws over random sequences of calls, properties, tasks that wait and are tried again, events, flows, access rules, and kinds and notes that a library adds. It is on [one page](https://github.com/developerz-ai/spec-lang/blob/main/docs/idea/01-language-card.md).
- **`spec-lang test`** checks a program and runs its examples, tests and laws in an interpreter: nothing is built, started or installed for it. A law that breaks comes with a short run of calls that breaks it, as a test to keep.
- **Commands to write with**: `init`, `run`, `repl`, `edit` by the names of a program's parts, `diff` and `edges` by what a program does, `fill` for the short bodies that a hole can have, `laws` for what was always true of the program and stands nowhere, `story`, `ask`, `retrace` of what an app wrote down, `view`, `explain`, `fmt`, `bench`, `doctor`.
- **`spec-lang land`** says whether a change may go in: its checks pass, and what it guarantees less than before is listed with an input that shows it, unless a commit says why.
- **`spec-lang prove`**: claims of types, operations, indexes, contracts and laws, for every input and not only the drawn ones. A small kernel checks each proof; what is wrong comes as a call that breaks it, and the rest is said to be open.
- **`spec-lang build`** prints the software: Rust, TypeScript, Ruby and C++, each as a project with a `bin/build` and a `bin/check` of its own. A form that a language cannot take is refused with `E-UNSUPPORTED` and its place.
- **Libraries**: `cli`, and `game` with `raylib`, in all four languages; `http`, a server that answers with the rules of a program, in all four languages. The others (web pages, jobs, storage, payments, science and more) are there to check and test with, and have no runtime yet.
- **For agents and editors**: `spec-lang mcp`; `spec-lang lsp`, with edits that mend a mistake and the run that breaks a law as a story; a VS Code extension with a test explorer, coverage and diagrams; a tree-sitter grammar, and what Neovim, Helix and Zed need for it.
- **To install**: a program without dependencies for Linux, macOS and Windows, by `install.sh`, `install.ps1`, `cargo binstall --git` or the action for GitHub workflows, with the licences of what it holds, sums, an SBOM and a signed statement of which workflow built each file. The one for Linux runs on every distribution and is as fast as one built on yours.

### Known gaps

- A printed app refuses a number past 2^53 in its store file.
- Printed code is slower than what a person would write by hand; [the to-do app](https://github.com/developerz-ai/spec-lang/blob/main/pocs/todo-app/README.md) has the measurement.
- `prove` leaves open what a loop keeps from round to round, and claims on `Float` and bytes.
- Nobody has run the extension for Zed.

[1.0.0]: https://github.com/developerz-ai/spec-lang/releases/tag/v1.0.0

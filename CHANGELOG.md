# Changelog

What changes for whoever writes a program, builds one or reads what the tools say. The form is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the numbers are [semantic versions](https://semver.org/spec/v2.0.0.html). The notes of a release are its section here.

## [1.0.0] - unreleased

spec-lang is a programming language for AI authors, and an instant feedback loop. The author writes logic: types with claims, rules, tests, and laws, which say what must always hold. An interpreter runs all of it in memory after every change, so a mistake is caught before there is software: nothing is compiled, started or installed for it. What holds, the compiler prints as a project in Rust, TypeScript, Ruby or C++.

A test asks what somebody thought of. A law is asked after every step of random sequences of calls, and finds the case nobody wrote: in a program that moves money, an account that pays itself. The report has the two calls that break the law, the same as a test to keep, and the line that mends the rule, tried on every check. In the [to-do app](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/pocs/todo-app/README.md) a counter that does not move is told 7 ms after the save, and a value of the wrong type after 5 ms: one small app, on a runner of GitHub with four threads, medians of three ([how it was measured](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/scripts/loop/README.md)).

**What you can do with it**

- **Write** the rules of a program with orders, money, deadlines, access, retries or crashes, by the names of its parts, and call them at once, without a build.
- **Check** them after every change, without a database, a network or a container; and prove a claim or a law for every input, where the prover finds how.
- **Change** them safely: see what two versions do differently by the smallest input that shows it, and what a change makes weaker before it goes in.
- **Print** a command-line app, a server or a small game, with a `bin/build` and a `bin/check` of its own, and give it to people. It answers each call as the interpreter does.
- **Work with an agent**, through a plugin, an MCP server or `--json`, or in an editor, through a language server.

**What is promised.** A program that uses only the core and the library `cli` keeps its meaning through every later 1.x, in the interpreter and in each printed language. The grammar, the codes of messages, the commands, the keys of `--json` and the store file of a printed app stay too. The other libraries, `game` and `http` among them, may change in a minor version, and a later version may find an old mistake with other draws. [Stability](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/docs/STABILITY.md) has the whole list, and what may move.

**What it does not do.** Nothing is printed for a database or a phone; web pages, jobs, storage and payments can be checked and have no runtime. Libraries of other people have no registry. `test` samples: a green run is no proof. `prove` leaves loops, `Float` and bytes open. Printed code is slower than what a person would write by hand, and on Windows it runs in WSL 2 only. Whether a model writes better software with it than with the same ideas in TypeScript has not been measured. The rest is under Limits, below.

**How to begin**, on Linux and macOS:

```bash
curl -fsSL https://github.com/developerz-ai/spec-lang/releases/latest/download/install.sh | sh
spec-lang init hello && cd hello
spec-lang test          # green; `init` has said which line to take out, and then a law breaks
spec-lang explain 1     # the first of ten short lessons
```

In PowerShell the first line is `irm https://github.com/developerz-ai/spec-lang/releases/latest/download/install.ps1 | iex`. In Claude Code, `/plugin install spec-lang --marketplace developerz-ai/spec-lang` gives an agent the language, the tools and a test after each change.

### Added

- **The language**, on [one page](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/docs/idea/01-language-card.md): types with claims, functions, rules that happen whole or not at all, state, tests, laws over random sequences of calls and over values, tasks that wait and are tried again, events, timers, flows with deadlines, access rules, units, money and dates, and the kinds and notes that a library adds. What is missing is refused with a code and its place, never guessed. [What runs](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/docs/idea/README.md#what-runs) goes through it form by form, each with the program that shows it.
- **`spec-lang test`** checks the program and runs its examples, tests and laws. One run says every wrong name and type, the first thing first; what passed runs again only when something it reads has changed, and `--watch` does so at every save. A law that breaks comes with the shortest run found that breaks it. Where a task calls the outside, replies are lost, machines crash and calls come twice without a test that says so. The same seed gives the same answer.
- **Checks are checked too.** One that can say nothing, as `assert n == n` or a `@guard` that lets everybody in, is an error. `--mutate` plants small mistakes and names those that no check notices; `--coverage` names the ways that none went.
- **To write with**: `init`; `run` and `repl` for a call without a build; `edit`, a change by the names of the parts, with what it broke; `fill`, the short bodies that the checks leave for a hole; `edges`, the inputs beside each guard; `laws`, what was always true and stands nowhere; `ask`, what no check can decide, as a question to a person; `fmt`.
- **To read with**: `story`, a check in plain words for whoever approves and reads no code; `view`, a declaration with what checks it, as text or a diagram; `explain`, each word, each message and ten lessons; `diff`, what two versions do differently, by the smallest input that shows it.
- **`spec-lang land`** says whether a change may go in: every check passes, and what is weaker than before is named with an input that shows it, unless a commit says why. What it only asks to be looked at, as a new way round a guard, ends with 0. `init --ci github` writes a workflow that runs `fmt --check` and `test` on each pull request, and not `land`.
- **`spec-lang prove`** proves claims of types, operations, indexes, contracts and laws for every input, where it finds how; the rest it calls `unknown`. A small kernel checks each proof, and runs are held against it. What is wrong comes as a call that breaks it. What a proof leans on is named, and so is what nobody looked into. A ledger in the project keeps what is proven, and says what a change has lost.
- **`spec-lang build`** prints a program as Rust, TypeScript on Bun, Ruby and C++. The project has the tests and laws of the program with it, a `bin/test` that is red when one fails, and a `bin/check` that is red when one is gone. One in Rust builds with the versions of its `Cargo.lock` or not at all. Every program of [the corpus](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/src/corpus/README.md) and every [proof of concept](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/README.md#proofs-of-concept) is run in the interpreter and in the four languages, and the answers are compared. A form that a language cannot take is refused with its place.
- **Apps**: a command line, a game in a window over raylib, and a server that keeps its data in a file and answers by the rules of the program, in all four languages. A task can ask another machine over TLS, again after a loss, with a key by which the other side knows the request; a task that the next try would do otherwise, so that somebody pays twice or never, is refused, as far as the text shows it. A secret over plain `http://` and a header line that the text of another one makes are refused. `retrace` makes the calls that an app wrote down again, and says which law they break.
- **[Libraries](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/libs/README.md)** for web pages, jobs, storage, payments, science, control and more, to check and test with. What in them needs a world outside has no runtime yet, and an app that comes to it is refused.
- **For agents**: `spec-lang mcp`, answers as `--json`, a [plugin](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/plugins/spec-lang/README.md) for Claude Code and a skill for the others.
- **For editors**: `spec-lang lsp`, with edits that mend a mistake and the run that breaks a law as a story; a VS Code extension with a test explorer, coverage and diagrams; a tree-sitter grammar, and what Neovim, Helix and Zed need for it.
- **To install**: one program without dependencies for Linux and macOS, on x86-64 and arm64, and for Windows on x86-64; by the installers above, `cargo binstall --git`, npm (`npx @developerz.ai/spec-lang init hello`) or an action for GitHub workflows. Each release has the licences of what it holds, sums, an SBOM and a signed statement of which workflow built each file.

### What it takes

| To | Takes |
|---|---|
| run `spec-lang` | nothing else: Linux or macOS on x86-64 or arm64, or Windows on x86-64 |
| print C++ | `clang-format` |
| build what it prints | one of Rust 1.89, Bun 1.4, Ruby 4.0, or CMake 3.28 with g++ 13 or clang 19, each or newer; `spec-lang doctor` says which of them a machine has |
| run what it prints | Linux or macOS, or WSL 2 on Windows |

### Limits

- A law is asked of 200 random sequences of up to 40 calls, unless told otherwise. A mistake that needs several calls in one order, or one moment to the nanosecond, can stay unseen.
- `prove` leaves open what a loop keeps from round to round, claims on `Float` and bytes, and laws about a sequence as a whole. A proof speaks of runs that do not run out of room: numbers of 128 bits, texts of 64 MiB, collections of ten million items.
- A printed server speaks HTTP/1.1 without TLS and does not count who asks how often: put a proxy in front of it. It serves no files, streams or websockets.
- The data of a printed app is one file, written whole at each change. A number past 2^53 in it is refused.
- That file fits only the version of the app that wrote it. With a state more, less or under another name, or a field more in a record, the next version stops and leaves the file as it is; [by hand](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/libs/cli/real/README.md#an-old-file-and-a-new-version) the data can be moved.
- An app takes no key or address from `env` or a file of settings, reads no JSON but the fields that the program names, and cannot be asked for the signature of a request that comes in.
- What the check of repeated tries does not see is named in [decision 023](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/docs/decisions/023-a-call-is-known-by-its-number.md): where money moves, give the call a key of its own.
- Printed code is not optimised, but that `xs = xs + [x]` on a list of a body is a push in all four languages, unless making `x` may write to `xs`; [the to-do app](https://github.com/developerz-ai/spec-lang/blob/v1.0.0/pocs/todo-app/README.md#results) has the measurement beside hand-written programs.
- A library of somebody else is a folder in `libs/`, and no lock file pins it.
- Nobody has run the extension for Zed. The one for VS Code installs from the file of the release, the others from a checkout.

### If you have built spec-lang from the source before

- Print your apps again. Earlier ones could be stopped or held up by a single request to their server, kept a green `bin/check` where a check had been taken out, and in Ruby read a state called `it` as empty.
- A task with `@retry` or `@idempotent` can be `E-OPEN` now; the message says why, and what to write. Look at what such an app has charged: a key made of `random.token()` or `now()` was another one in each try.
- The file of an app with timers, deadlines or runs has names now where it had places, and one of an earlier build is `unreadable`: finish its runs with the old app, then put `"due_next":[]` there. The keys of its calls change once, too.
- In a reply of `--json` a `counterexample` has a `test` only where one can say what broke; where none can, or none is written for it yet, `noTest` says so in its place.
- Run `spec-lang prove` anew. No proof of an earlier build counts: some were wrong, and `prove --check` refuses their ledger.
- The log of calls (`<BIN>_LOG`) and the lock files of a store were readable by other users of the machine. New ones are their owner's alone; `chmod 600` those that are there.
- Whoever renamed a `fn`, a rule or a law inside a type in an editor looks at `moves` in `spec-lang.lock`: each line is the name today and the first one.

[1.0.0]: https://github.com/developerz-ai/spec-lang/releases/tag/v1.0.0

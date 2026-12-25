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
- **`spec-lang build`** prints the software: Rust, TypeScript, Ruby and C++, each as a project with a `bin/build` and a `bin/check` of its own. A form that a language cannot take is refused with `E-UNSUPPORTED` and its place. Of an app that keeps nothing between two runs it says which states are forgotten, and the note that would keep them.
- **Libraries**: `cli`, and `game` with `raylib`, in all four languages; `http`, a server that answers with the rules of a program and `http.call`, by which a task asks another machine, in all four languages. The others (web pages, jobs, storage, payments, science and more) are there to check and test with, and have no runtime yet.
- **For agents and editors**: `spec-lang mcp`; `spec-lang lsp`, with edits that mend a mistake and the run that breaks a law as a story; a VS Code extension with a test explorer, coverage and diagrams; a tree-sitter grammar, and what Neovim, Helix and Zed need for it.
- **To install**: a program without dependencies for Linux, macOS and Windows, by `install.sh`, `install.ps1`, `cargo binstall --git` or the action for GitHub workflows, with the licences of what it holds, sums, an SBOM and a signed statement of which workflow built each file. The one for Linux runs on every distribution and is as fast as one built on yours.

### Fixed

- **`spec-lang prove` could call a false law or promise `proven`**, in every build so far, where no drawn run came to the mistake. The programs it could be wrong about:
  - A function value that is kept in a name, a list or a map, or given to a function, writes a state, and is called in a loop, for each member of a list, in the condition of a `while`, before a failure that is handled, or by a `@pre` or `@post`. Also a rule that is called in the condition of a `while`. A claim inside such a function was shown for its first call only.
  - A function asks a library twice, and the two answers were taken to be one.
  - A call or a law is stopped on its way: by a promise that the default of a parameter breaks, or by a range of more than ten million numbers that is made a list.
  - A type has no value at all, as `Int where self > 3 and self < 2`: whatever stands beside a call that promises one, or beside a law with a parameter of it, was called proven.
  - The law leans on another one, which a rule of another module or the deadline of a flow breaks.
  - Private rules that call only each other, and that nobody else calls yet, write what the law reads. `spec-lang test` did not begin a trace behind them either; both do now.
  - `fits` of `xs.sum()` said nothing of the sums on the way to it.
  - A function reads a state with an `@access`, and its promise leans on a `where` about all the rows, as `self.size >= 1`: whoever asks sees only some of them. It is now proven for these too, or the report says over whose rows it is not.

  A call that runs out of room is no part of any proof, and the report says so now: numbers of 128 bits, 64 MiB of text, ten million items. No proof of an earlier build counts any more: `spec-lang prove --check` refuses its `spec-lang.ledger`, and `spec-lang prove` writes it anew.
- **`spec-lang prove` names what a proof does not cover, wherever the proof stands.** One that leans on a promise which is not proven, or which a `foreign` body makes, says which, and the ledger's row of a law says who else writes the states it speaks of. The ledger is format 3 for it; `spec-lang prove` writes one of format 2 anew.
- **`spec-lang prove` said "0 pieces not looked into" where it had not looked.** A `@pre` or the type of an argument that is owed by an event, a timer, a user, the arm of a handler or a question of an `@access` is named now, and so are a `machine` body, a `foreign` one, the arms of a handler and a generic function that nothing calls; in the text, in `--json` and in the ledger. A rule that writes rows with an `@access` is held to what it asks of its callers.
- **A proof that leans on a promise which a call breaks is not called `proven` any more**, but `unknown`, with the promise. And where a row is there and an `@access` may refuse the write, the report says so.
- **`spec-lang prove` says what the ledger loses**: each claim that stood there as proven and is not any more, and why. A ledger of a later version stays as it is, and a key that nobody knows is refused.
- **`spec-lang prove` runs every branch it can.** It asks its own search for inputs that lead where no drawn run came, holds a run against the proof there, and breaks claims that way which it used to leave open: a date before the first day of the calendar, a factorial that no longer fits. The report counts the branches that no run came to. A run that breaks a claim with a proof was overlooked where a part of the declaration was not looked into; now it counts, and the claim is not proven.
- **A law with a parameter that has no value turned the laws beside it red.** `spec-lang test` said `E-GEN` of each of them and had tried none. Now the law that asks for the value is red, and the others are tried.
- **`spec-lang prove` called itself wrong where a program was right**: `E-PROVE-UNSOUND`, and claims without the proof that they have, where a rule has a loop and a run failed at something else with the same error: a write that an `@access` refuses, a `fail` of the text, an operation in a function that it calls. In a large rule, or with a small `--budget`, also where one of its claims was not looked into.
- **`spec-lang prove` ran a function that never ends twenty times as often as it was asked to**, each time to the last step it allows.
- **Printed Ruby could read a state called `it` as `nil`**, in a block without parameters: a wrong answer, with nothing said. Other words that one of the four languages keeps for itself (`async`, `BEGIN`, `_1`, `SIGTERM` and more) did not build or load. Each of them is a name now, in every place that takes one. Print such a program again.
- **`bin/test` of a printed TypeScript or C++ project ended with 0 when a check failed.** Whoever has it in a CI has been green whatever was wrong: print the project again. In all four languages it ends with 1 now when a check fails, or meets a hole (`?name`), which Ruby let pass too. In TypeScript the line of a check that did not pass says why. `bin/check` of an app was red for a check that failed all along.
- **A printed server could be stopped from outside, or held for minutes, by one request or a few**: a body of many names, a variant with a value it does not have, large bodies at the same time, a connection that stays silent; in Ruby and TypeScript a store that could not be written ended it too. Print a server again that an earlier build has printed. The log of calls (`<BIN>_LOG`) could be read by other users of the machine, and the lock files of a store be held by them: new ones are their owner's alone, and one that is there keeps its mode, so `chmod 600` it, or delete it while the app does not run. An app that was killed while it wrote its store left a copy of it, `<store>.<pid>.tmp`; the first write of one that is printed again removes those. An app in C++ wrote the keys of its TLS connections to the file that `SSLKEYLOGFILE` names, and does not any more.
- **A type took over the labels of what its `decode` gives.** Logs and reports hid values that nobody had marked as private. The other way round, a marked value that is shown, was looked for and not found.
- **A default could read a state behind a name that it binds itself**, as in `fn left(n: Int = sold.filter(it > 0).size)`, though one that reads a state is refused, `E-EFFECT-KIND`. Now this one is, too: ask the state in the body, or name another parameter in the default.
- **`spec-lang test` ended with a stack overflow** where a `fn` reads rows whose own `@access` asks that `fn`. An `@access` is asked of all the rows there too now, as in what is printed. A `fn` that can only be answered by asking itself is `E-DECL-CYCLE`.
- **`edges`, `laws`, `test --coverage` and a warning could answer otherwise the next time**, or with another number of threads. The same question has the same answer.
- **Tasks that start or await each other for ever** had no answer. After 100,000 turns that follow one call the run ends and names them.
- **A pretend changes only what it remembers itself.** One that wrote a `state` of the program is refused with `E-STATE-FOREIGN`: no law knew of that write.
- **`spec-lang test` ruled out starts by a law that time breaks**: a law about a record that a deadline moves says where the traces of another law start only if time passes in its own.

### Known gaps

- A printed app refuses a number past 2^53 in its store file.
- Printed code is slower than what a person would write by hand; [the to-do app](https://github.com/developerz-ai/spec-lang/blob/main/pocs/todo-app/README.md) has the measurement.
- `prove` leaves open what a loop keeps from round to round, and claims on `Float` and bytes.
- Nobody has run the extension for Zed.

[1.0.0]: https://github.com/developerz-ai/spec-lang/releases/tag/v1.0.0

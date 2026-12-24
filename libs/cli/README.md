# `cli`

A program its user runs from a shell: one command per rule, its parameters the arguments, its states kept in a file between runs. The form is in [`vocab.slg`](vocab.slg); what each piece means, byte for byte, is the todo POC's [vocabulary card](../../pocs/todo-app/docs/cli-vocabulary.md) and [contract](../../pocs/todo-app/docs/contract.md), which a runtime in `real/` must follow.

| Adds | Form | Checked here |
|---|---|---|
| trigger | `@on(cli("add"))` on a rule | one text argument |
| app note | `@bin("todo")` | one text |
| app note | `@store(file(".todo.json"))`: every state of the modules whose rules the app can reach ([the file](real/README.md#the-store)) | a `Store`, whose one variant is `file(path)` |
| handler `out` | `out.line(text)` in a rule; effect `out.write` | a rule sends it, a `fn` cannot |
| test handler | `out.text` in a test | read by tests only, in any module |

`contract.slg` is empty: arguments, the store and standard output are the runtime's, not calls a program makes. `pretend.slg` keeps the lines a test sent: a rule refused rolls its lines back with its writes, and each test starts with none.

## What a user writes

An argument is a literal of the parameter's type without its frame, no quotes, no `date".."`. It is the same in every language, and a `Date`, a `Url`, a `Decimal` and an amount of money have the same text in the file.

| Type | Argument | None of it |
|---|---|---|
| `Int`, a range, `u8` to `i64`, `Id[Order]` | `12`, `-3`, `007`: digits, and a `-` before them | `+1`, `1e3`, what is beyond an `Int` or the word |
| `Text`, one of a size, `Token` | as it is given | what is not UTF-8, or has another size |
| `Decimal[2]` | `19.90`, `19.9`, `-20` | `1.234`, whose last digit has no place; `.5`, `+1`, `01`; more than 38 digits, zeros at the end counted |
| `Money[EUR]` | `19.90EUR`, `20EUR` | `20`, `20USD`, `20 EUR` |
| `Bool` | `true`, `false`; one with a default is a flag, `--early` | `yes`, `True` |
| `Time` | `90s`, `-1500ms`: one whole number and one unit of `d h min s ms us ns` | `90`, `1.5h`, `1h30min` |
| `Date` | `2026-12-23`, from `0001-01-01` to `9999-12-31` | `2026-2-3`, `2026-02-29`, which no calendar has |
| `Url` | `https://a.example/x?y=1`: with a host, in the [normal form](../../docs/idea/28-standard-library.md#url), without a `\`, a `{` and a `}` | `https://a.example`, whose normal form ends in `/`; `HTTPS://a.example/`; `/x` |
| a sum without data | the name of a variant in lower case, `high` | |
| `Option[T]` with a default | a flag with one word, `--due 2026-12-23` | |
| `Set[T]` with a default | a flag that may stand again, `--tag a --tag b` | |

What is none of its type, a claim included, is a usage error, `error: --due: not a Date`, with exit code 2. No other type has an argument, and no two rules of an app have one command: `spec-lang build` says so, `E-UNSUPPORTED` at the rule.

## What an app keeps

The file of `@store` holds the states of the modules that have a rule the app can reach; a state that is only read, or only changed by the rules of tests and laws, is not in it and has its first value in every run. The apps of one program in different languages read each other's file when they reach the same modules.

- **Not its own file.** One that holds another state, or lacks one, was written by another app or an older version of this one. The app names the state, ends with exit code 3 and leaves the file as it is. There is no migration: a program that adds a state reads no file from before.
- **Names in the file.** A state's name, or its whole path (`shelf.books.count`) when two of them share it. So is one called `version`, since that is the file's own key.
- **`Option` in `Option`.** `none` is `null`; `Some(none)` is `{"some":null}`.
- **Too much for it.** An `Int` beyond 2^53, or more than 64 arrays and objects one in another with the file itself as the first, is refused with `full`, and nothing is written.
- **Another place.** The variable `<BIN>_STORE` says where the file is, with `_` for each `-` of the name: `BOOK_SHELF_STORE` for `@bin("book-shelf")`.

- **Several at once.** Commands on one store wait for each other, 30 s at most; then one ends with `Contended`, exit code 1, and has changed nothing. What a command has answered is in the file.

The whole format is in [`real/README.md`](real/README.md#the-store).

## An app in which something waits

A timer, a deadline, an event or a task works in an app as it does in a test, with the real clock for `clock.advance`. Each command first does what fell due since the last one, each thing once and at its own time. `<bin> serve` stays and does it when it is due. A kill at any moment loses nothing and does nothing twice; the one line that can come twice is one that was being sent. [What waits](real/README.md#what-waits) has the rules, `src/corpus/app-remind` and `app-parcels` are examples. Every language runs such an app, and each goes on from the file that another left.

## Limits

- One POC wrote it, for one program. How a parameter becomes a flag or a word is the runtimes' and no declaration here, so `spec-lang test` does not say that one has none; `spec-lang build` does.
- `@store` has one variant. Another kind of store is a new variant here and a new branch in every runtime.

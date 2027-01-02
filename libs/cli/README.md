# `cli`

A program its user runs from a shell: one command per rule, its parameters the arguments, its states kept in a file between runs. The form is in [`vocab.slg`](vocab.slg); what each piece means, byte for byte, is the todo POC's [vocabulary card](../../pocs/todo-app/docs/cli-vocabulary.md) and [contract](../../pocs/todo-app/docs/contract.md), which a runtime in `real/` must follow.

| Adds | Form | Checked here |
|---|---|---|
| trigger | `@on(cli("add"))` on a rule | one text argument; a command of each app that names the rule in `rules:`, and of no other |
| app note | `@bin("todo")`: the file that somebody starts; without the note it has the app's name, `book-shelf` for `app BookShelf` | one text. `spec-lang build` takes letters, digits, `.`, `_` and `-`, and no name that the build of that language has for something else, as Cargo has `build` and CMake `test` |
| app note | `@store(file(".todo.json"))`: every state of the modules whose rules the app can reach ([the file](real/README.md#the-store)) | a `Store`, whose one variant is `file(path)` |
| handler `out` | `out.line(text)` in a rule; effect `out.write` | a rule sends it, a `fn` cannot |
| test handler | `out.text` in a test | read by tests only, in any module: what this test has said, not one that it starts from |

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
| a sum without data | the name of a variant, `High`, or in lower case, `high`; [over HTTP](../http/README.md) it is `High` alone | the lower case of two: of `Ana` and `ANA` each is written as it is; one that the claim of its type refuses, which `--help` leaves out |
| `Option[T]` with a default | a flag with one word, `--due 2026-12-23` | |
| `Set[T]` with a default | a flag that may stand again, `--tag a --tag b` | |

What is none of its type, a claim included, is a usage error, with exit code 2, and says what one looks like: `error: --due: not a Date, such as 2026-12-23`, `error: <price>: not a Price, such as 2.50EUR`, `error: <count>: not a Int: 1 to 20`. Of a sum it names the first five words that are right, `error: <who>: not a Person: ana, bo`. A text, and a type whose claim refuses all that the compiler tries, is told by its name alone. A word that no parameter takes is told, `error: unexpected argument "x"`, but of a rule with a `@pii` or `@secret` parameter its place alone, `error: argument 4: unexpected`: it may be the value of that one. In an app with such a rule a command that there is not is told so too, `error: argument 1: unknown command`, for whoever leaves the command out says a value first. No other type has an argument, and no two rules of an app have one command: `spec-lang build` says so, `E-UNSUPPORTED` at the rule, and what a command takes instead: of a list a call for each item, of a record a parameter for each part.

**A reply is not shown.** A command prints what its rule says by `out.line(..)`, and a rule that ends with a value and says nothing leaves whoever called it with nothing to read and exit code 0. Where an app names such a rule, and no request calls it that is told the reply, `spec-lang build` says so in its last line. A rule that other rules or tests ask for its value is right as it is.

## What an app keeps

An app without `@store` begins anew with every command. `spec-lang build` prints it all the same, and says so: `forgets when it ends: tally.marks`. The file of `@store` holds the states of the modules that have a rule the app can reach; a state that is only read, or only changed by the rules of tests and laws, is not in it and has its first value in every run. The apps of one program in different languages read each other's file when they reach the same modules.

- **Nothing in it is hidden.** The file is its owner's alone, mode 0600, and all of it is in clear. On a command line a label, `@secret` or `@pii`, keeps a value out of answers, lines and the log; the reply of a server of [`http`](../http/README.md#the-server) holds it. No label keeps it off the disk.
- **Not its own file.** One that holds another state, or lacks one, was written by another app or an older version of this one. The app names the state, ends with exit code 3 and leaves the file as it is. There is no migration: a program that adds a state reads no file from before.
- **Names in the file.** A state's name, or its whole path (`shelf.books.count`) when two of them share it. So is one called `version`, since that is the file's own key.
- **`Option` in `Option`.** `none` is `null`; `Some(none)` is `{"some":null}`.
- **Too much for it.** An `Int` beyond 2^53, or more than 64 arrays and objects one in another with the file itself as the first, is refused with `full`, and nothing is written.
- **Another place.** The variable `<BIN>_STORE` says where the file is, in capitals and with `_` for each `-` and `.` of the name, and one in front of a digit, for a shell sets no other variable: `BOOK_SHELF_STORE` for `@bin("book-shelf")`, `_7_UP_STORE` for `@bin("7-up")`.

- **What a write costs.** Each command that changes something writes the whole file anew and waits until it is on the disk, so that what was answered is there after a power cut too. That takes a folder that the app may read and that can be flushed: where it may only write, or where the flush fails, it answers all the same, and a power cut can take the last writes ([what lasts](real/README.md#the-store)). On Linux a small store took 2 to 7 ms a request and one of 1 MB 50 to 300 ms (a server with one caller, the median of 600 requests in each language, 2026-12-25, on a busy machine). So the time goes with the number of writes and the size of the file, not with what changed. A program that writes often does more in one write: a rule that takes a `List` writes once for all of it, and a server of [`http`](../http/README.md#the-server) once for all requests that wait together. And a state keeps what a rule still needs, no more.
- **Several at once.** Commands on one store wait for each other, 30 s at most; then one ends with `Contended`, exit code 1, and has changed nothing. What a command has answered is in the file.

The whole format is in [`real/README.md`](real/README.md#the-store).

## A log of its calls

While the variable `<BIN>_LOG` names a file, an app writes each call of a rule there, one line of JSON a call, in the order in which the store saw them: `BOOK_SHELF_LOG=calls.log book-shelf add Emma`. `spec-lang retrace calls.log` makes these calls again in the interpreter and says where the app did something else than its source.

```text
{"world":{"version":1,"visits":[]}}
{"rule":"visits.add","args":{"day":"2026-12-23","at":"https://a.example/"},"ok":null,"from":"6b1f290f977361c6"}
{"rule":"visits.move","args":{"no":7,"days":1},"fails":"NoVisit","from":"541f57630afa0f9c"}
```

| Key | Holds |
|---|---|
| `rule` | the whole name of the rule |
| `args` | the arguments by the names of the parameters, as the file has a value of the type. One that the user left out is not there: it is the default of the rule |
| `ok`, or `fails` | what the rule gave, `null` for nothing; or the name of the error it failed with |
| `from` | the hash of the store that the call read: FNV-1a, 64 bits, over its bytes, as 16 digits, `cbf29ce484222325` where there was none. It is left out where a state has a label and there is a store: whoever knows the program could try short values until the hash is right. `retrace` then follows the log up to the first call with something `hidden`, and cannot see that a call is missing |
| `hidden` | the names of the arguments that are not shown, and `reply` where what it gave is not. It is there when there is one: a value with a [label](../../docs/idea/01-language-card.md), or with one in a part of it, and an `Int` beyond 2^53, which the file cannot hold either |
| `world` | on a line of its own: before the first call into an empty log the store that it begins with, and where there is no file yet the first value of each state, as a file would have them; and behind a call that has something `hidden` and wrote the store, what is in it then, for nobody can make that call again and the next goes on from there. It is `null` when a state in it has a label |

- **When.** After the store is written and before its lock is let go, all lines of a call in one write at the end of the file. An app that is killed in between leaves that one call out, and `from` of the next line says so. The log is opened before anything else is done, and one that is not there is made for its owner alone, for it has what the store has: one that cannot be is `error: log <path>: unwritable`, exit code 3, and the rule is not called.
- **What is no line.** A usage error, a store that cannot be read or written, `Contended`, and a call at which the program stops (`E-CLAIM`): nothing was done.
- **Two readers at once** hold the lock together, so their lines may stand in either order, and each may begin an empty log.
- **An app without a log.** One without `@store`, one with a server of [`http`](../http/README.md#the-server), and one whose calls are not all that happens, for something in its program waits, reads the clock or draws (`now()`, `Id.fresh()`, `random.int(..)`). It says so on standard error, `no log: ..`, and does what it is asked.

## An app in which something waits

A timer, a deadline, an event or a task works in an app as it does in a test, with the real clock for `clock.advance`. An app has the timers that it names under `rules:`. Without one that writes a state of the app, or beside something else that waits, falls due or reads the clock, it would do something else than the program: `spec-lang build` refuses it, `E-UNSUPPORTED` at the timer. Any other that no app of the program names is told in the last line of `build`, `not in this app: the timer m.sweep`. Each command first does what fell due since the last one, each thing once and at its own time. `<bin> serve` stays and does it when it is due. A kill at any moment loses nothing and does nothing twice; the one line that can come twice is one that was being sent. [What waits](real/README.md#what-waits) has the rules, `src/corpus/app-remind` and `app-parcels` are examples. Every language runs such an app, and each goes on from the file that another left.

## Limits

- One POC wrote it, for one program. How a parameter becomes a flag or a word is the runtimes' and no declaration here, so `spec-lang test` does not say that one has none; `spec-lang build` does.
- `@store` has one variant. Another kind of store is a new variant here and a new branch in every runtime.
- Apps run on Linux and macOS. Once a week those in Rust and TypeScript are killed on a Mac and meet strangers there; one in Ruby and one in C++ only have to be built and give an answer. The one in TypeScript locks its store through glibc or the library of macOS, by name: on a Linux with musl, like Alpine, there is neither, and nobody has tried it.

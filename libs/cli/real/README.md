# `cli` runtimes

One directory per language: `rust`, `ts`, `ruby`, `cpp` ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)).

## What a runtime implements

It reads the **app manifest** `spec-lang build` emits beside the program's code: the app, its library notes with their arguments by parameter name, its rules with their parameters, types and triggers. The program's code is printed from the LIR; the runtime adds:

| From the manifest | The runtime does |
|---|---|
| each rule with trigger `cli(command)` | a command `<bin> command ...`; parameters become arguments by [one table](../README.md#what-a-user-writes); `--help` lists every command |
| `@bin(name)` | the executable's name |
| `@store(file(path))` | load [the store](#the-store) before the rule, one lock around it, an atomic replace after it; an unreadable one exits 3 and is never written over |
| a refusal `fail E` | `error: E` on standard error, exit 1; a usage error exits 2 |
| a stop: a broken claim, an `Int` that has no room | `error: E-CLAIM: ` and a message, exit 1; nothing is written |
| handler `out`: `line(text)` | one line on standard output, sent only after the rule commits |
| events, timers, deadlines, kept replies, chance | [what waits](#what-waits) |
| handler `out`: `text` | in the printed tests, every line sent in that test, each ending in a newline |

The arguments and messages are the [contract](../../../pocs/todo-app/docs/contract.md)'s. A runtime is right when the program's own checks, printed with it, report what `spec-lang test` reports, check by check, and when the POC's parity suite passes.

## The store

One format, so that the app of one language reads what another wrote. `src/corpus/app-store` plays the same app in every language against the same bytes.

**Which states.** Those of the modules that hold a rule the app can reach: only a rule of its own module writes a state, so every other keeps its initial value in any run of the app. `AppModel.states` (`src/crates/emit/src/model.rs`) says which and by which key; a runtime takes both from the manifest. The key is the state's name, or its whole path (`shelf.books.count`) when two stored states share the name, or when it is `version`.

**Where.** At the path of `@store`, from the working directory, or where the variable `<BIN>_STORE` says when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`. A message names the path as it was given. An app without `@store` keeps nothing, whatever the variable says: each run begins at the first value of every state.

**The lock.** `flock(2)` on `<path>.lock`, which is created when missing and never deleted: shared for a rule that only reads, exclusive for one that writes, held from before the read until after the write. A command tries without blocking for up to 30 s and then ends with `error: Contended` and exit code 1, having changed nothing. The pause between two tries is 1 ms at first and twice as long each time, up to 50 ms; of each a random part is slept, from half to all, so that those who wait do not all try at once. The same rule in every language, since programs of all of them wait for one lock.

**The document.** `{"version":1,<states>}` and a line feed: first the states that are not a `List`, a `Set` or a `Map`, then those that are, each group in declared order. No other white space.

| Type | JSON |
|---|---|
| `Int`, a range, `u8` to `i64`, `Id[Order]` | a number without a fraction or an exponent, at most 2^53 either way; a larger value is `full` |
| `Text`, one of a size, `Token` | a string: `\"`, `\\`, and U+0000 to U+001F as `\u000a` with small hex digits; everything else raw UTF-8 |
| `Bool`, `()` | `true` or `false`; `null` |
| a sum | `"Name"` for a variant without data, else `{"Name":{<field>:<value>}}` |
| a record | an object of its fields, in declared order |
| `Option[T]` | `null` or the value; where `T` is itself an `Option` or `()`, `null` or `{"some":<value>}` |
| `List`, `Set`, a tuple | an array; a `Set` ascending |
| `Map[K, V]` | an array, ascending by key: of the values, when `V` is a record whose first field is declared of type `K` and every value holds its own key there; else of `[<key>,<value>]` |
| `Time` | a string of its nanoseconds in digits, `"1766448000000000000"`: most readers of JSON lose digits of a number beyond 2^53 |
| `Date`, `Url`, `Decimal[2]`, `Money[EUR]` | a string of its text, `"2026-12-23"`, `"https://a.example/x?y=1"`, `"19.90"`, `"19.90EUR"`: what is [no argument](../README.md#what-a-user-writes) of the type is none here |
| an alias, a claim | as the type it names |

**Read.** Any valid JSON of that shape, whatever its white space, the order of its keys and entries, and its escapes. A `Map` of such records takes values and pairs. No key twice in an object, no value twice in a `Set`, no key twice in a `Map`; every value is of its declared type, claims included; every law that [binds a stored world](../../../src/crates/lir/README.md) holds, the states that are not in the file at their initial value.

**Refused**, with exit code 3, and the file stays as it is:

| The file | Message after `error: store <path>: ` |
|---|---|
| holds a state the app does not store: the first in the file | `unreadable: unknown state "x"` |
| lacks a state the app stores: the first in the order above | `unreadable: no state "count"` |
| is anything else but such a document | `unreadable` |

A document has at most 64 arrays and objects one in another. A world that needs more is not written, as one with a larger `Int` is not: `error: store <path>: full`, and the file stays as it is.

The first two ask for a document that is JSON and whose `version` is 1, and go before any look at a value. They are another app of the same program, or another version of this one: what it wrote is not this app's to drop.

## What waits

For an app of a program with events, tasks, timers (`every`, `cron`), deadlines (`after`), kept replies or chance. The meaning is [the world](../../../src/crates/lir/README.md#the-world)'s: an app is that world, moved by the system's clock as `clock.advance` moves it. So what a law was checked for holds of the app too, and the app's world is a function of its commands, their times and what chance gave. No kill changes it, and no time spent switched off.

**Time.** `now()` is the time since 1970-01-01 00:00 UTC by the system's clock, in whole milliseconds, and never less than the store has seen. A new store begins at that time: a timer is due at its first time after it, and a place of the initial world has been where it is since then. Whatever is due is done before anything else happens, the first first. It sees **the time it was due** as `now()`, however late it is, and each due time comes once: a day switched off is 24 runs of `every(1h)`, not one and not none.

**A turn** is one hold of the exclusive lock: read the file and the clock, commit, write once, let go. Killed before the write, nothing of the turn happened, and the next turn does it; after it, all of it did. So a delivery, an attempt of a task, a kept reply and what they changed are never apart. A turn ends after 10,000 calls, and the next goes on; a command whose rule had no room in it comes in the next. Of what is ready it takes the first, never a drawn one. One that changed nothing but the time and the number of commits is not written before the file is a minute behind, since it will be done again, the same: an idle `serve` with `every(1s)` writes once a minute. Nobody sleeps with the lock.

| | Does |
|---|---|
| a command | reads the clock once, for what is due and for its rule; does what is due, its rule, then all that is ready, and ends. A refusal undoes the rule alone. A run that sleeps until its next attempt stays in the store. A rule that only reads takes the shared lock and writes nothing, unless something is due, ready or not sent |
| `<bin> serve` | stays: a turn, then sleep until the next due time, 1 s at most, and look at the clock and the file again. So it sees what another process wrote, a clock that was set and a machine that slept. It takes no arguments, and `--help` lists it last. Only an app in which something can fall due has it |

SIGINT and SIGTERM end `serve` with exit code 0, after the turn under way and its lines. It does not give up on the lock; an unreadable store ends it with 3, a standard output that nobody reads any more with 1, `error: standard output is closed`, and what was not sent stays kept.

**Lines.** What a command's own rule says is its answer, sent after the write as ever and before any other line. Every other line is kept in the file, by the write of the commit that said it, until it was sent. Who sends holds `flock` on `<path>.out.lock`: `serve` as long as it lives, so a second one ends with `Contended`; else a command that finds it free. A command tries for it, and lets go when no line is left, only under the store's lock. The sender writes the kept lines at once, in order, without the store's lock, then takes them out in a turn. **No line is lost, and one comes twice only when the process is killed between those two.** No output can do better: a terminal does not say what it has shown. So a line that must count once carries a number, as those of `src/corpus/app-remind` do.

**Catching up is seen.** When what is due does not fit into one turn, the app says so on standard error at the end of the first, `catching up: due since 2025-12-23T00:00:01.000Z`, and when it is done, `caught up: 86400 done`. How many there will be nobody knows before: a deadline can follow from any of them.

**In the file**, after the app's states: `"kernel":{"code":{..},"lines":[..],<states>}`, the states of the module `kernel` by the table above and in its order. A state of the program called `kernel` goes by its whole path. An attempt ends in the turn it began in, so the journal of a run is always empty there.

**A run finishes on the body it began with** ([22](../../../docs/idea/22-lifecycle.md)). `code`, which only a program with tasks has, holds for each task of which a run lives `"parcels.bring":["9f3c0a71d25be846",3]`: a hash, and the number of the first such run. The hash is of what a pass evaluates by itself (`print::pass` of the LIR): guards, body, `@retry` and `@within`, with every `fn`, constant, claim and type they reach. A rule that a step calls is not in it, since a pass has of it what it gave: it may be mended meanwhile. Where the hash is another, the app ends with exit code 3, leaves the file as it is, and says the way out: `error: store <path>: run 3 of "parcels.bring" was begun by another version of this program, which can finish it`. That version's `serve` does, or a command of it when the run is due.

**Chance.** `random.int` and `random.token` are the system's, new at each call. `Id.fresh()` is the world's: a seed drawn when the store begins and a count, both in the file, so no two are equal.

**Without `@store`** all of it is in memory, as long as the process lives.

**Refused** when the app is built, `E-UNSUPPORTED` at file and line: a timer whose rule is not among the app's, since the app moves the time past it; a command `serve` of the program's own; a task in an app without `@store`, since a kill would lose which of its steps were done; a command that is a task, since nobody says what it answers while its run sleeps; a task that waits for the run of another, which can take longer than a turn, since the store has no journal.

**In a test from outside**, `<BIN>_CLOCK` names a file that says the time in place of the system's clock: milliseconds since 1970 in digits, read at each look. The corpus judge [kills an app](../../../scripts/corpus/README.md#an-app-that-is-killed) at drawn moments by it, and asks the engine for the same world.

## Limits

- The manifest's shape is each printer's own data; the LIR fixes what it carries, not how a runtime reads it. The four runtimes were lifted from the todo POC's hand-written backends, so a second `cli` program will find what they lack.
- A state added, renamed or taken away makes the old file one of another version: refused by name, and nothing here moves it over.
- A `Shape` of the app model is what a store can hold: a state of another type (`Float`, `Bytes`, a number with a unit that is no money) refuses the app with `E-UNSUPPORTED`.
- A clock that was wrongly far ahead has done every due time up to there, for good. `now()` then stands still, and nothing falls due, until the real time has caught up.
- A call to the outside from a task (`http`) is not lowered yet. It will be the last of its turn, with a write before it and one for its reply.
- Catching up takes as long as it has calls, before the first command answers. The app of `src/corpus/app-remind` with two reminders, in TypeScript, takes 0.5 s of processor time for a day of `every(1s)` and 1.8 s for a week, 604,800 calls: some 3 µs a call, so a `list` takes longer than a few seconds from about a million on (measured once, on a busy machine).
- A stop (a broken claim, a `?hole`) in something that waits ends the app, and its turn is not written: the next start meets it again.

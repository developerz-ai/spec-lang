# `cli` runtimes

One directory per language: `rust`, `ts`, `ruby`, `cpp` ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)).

## What a runtime implements

It reads the **app manifest** `spec-lang build` emits beside the program's code: the app, its library notes with their arguments by parameter name, its rules with their parameters, types and triggers. The program's code is printed from the LIR; the runtime adds:

| From the manifest | The runtime does |
|---|---|
| each rule that the app names in `rules:` and that has the trigger `cli(command)` | a command `<bin> command ...`; parameters become arguments by [one table](../README.md#what-a-user-writes); `--help` lists every command |
| `@bin(name)`, or the app's name | the executable: the manifest has its name, and what the names of its variables begin with, so no runtime makes one of the other |
| `@store(file(path))` | load [the store](#the-store) before the rule, one lock around it, an atomic replace after it; an unreadable one exits 3 and is never written over |
| a refusal `fail E` | `error: E` on standard error, exit 1; a usage error exits 2. An `error` of [`errors`](../../errors/README.md) says its sentence too, `error: NotPaid: ticket 2 is not paid`, on that one line: a control character of a value, or one that turns the direction of a line, stands there as in a literal, `\n` or `\u{202E}`. A backslash stays one. A sentence that stops, or is empty, is left out |
| a stop: a broken claim, an `Int` that has no room | `error: E-CLAIM: ` and a message, exit 1; nothing is written |
| handler `out`: `line(text)` | one line on standard output, sent only after the rule commits |
| events, timers, deadlines, kept replies, chance | [what waits](#what-waits) |
| parameters, results and states with a label | the variable `<BIN>_LOG` names a file: a line for each call, by [one table](../README.md#a-log-of-its-calls), under the store's lock |
| handler `out`: `text` | in the printed tests, every line sent in that test, each ending in a newline |

The arguments and messages are the [contract](../../../pocs/todo-app/docs/contract.md)'s. A runtime is right when the program's own checks, printed with it, report what `spec-lang test` reports, check by check, and when the POC's parity suite passes.

## The store

One format, so that the app of one language reads what another wrote. `src/corpus/app-store` plays the same app in every language against the same bytes.

**Which states.** Those of the modules that hold a rule the app can reach: only a rule of its own module writes a state, so every other keeps its initial value in any run of the app. `AppModel.states` (`src/crates/emit/src/model.rs`) says which and by which key; a runtime takes both from the manifest. The key is the state's name, or its whole path (`shelf.books.count`) when two stored states share the name, or when it is `version`.

**Where.** At the path of `@store`, from the working directory, or where the variable `<BIN>_STORE` says when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`. A message names the path as it was given. An app without `@store` keeps nothing, whatever the variable says: each run begins at the first value of every state.

**The lock.** `flock(2)` on `<path>.lock`, which is created when missing and never deleted: shared for a rule that only reads, exclusive for one that writes, held from before the read until after the write. A command tries without blocking for up to 30 s and then ends with `error: Contended` and exit code 1, having changed nothing. The pause between two tries is 1 ms at first and twice as long each time, up to 50 ms; of each a random part is slept, from half to all, so that those who wait do not all try at once. The same rule in every language, since programs of all of them wait for one lock.

**The file.** A write makes a new file beside it, `<path>.<pid>.tmp`, which only its owner may open, flushes it, renames it over the store and flushes the folder. So the store is readable by its owner alone from the first write on, and again after each: a mode or an owner that somebody else gave it is gone with the next. A process that is killed as it writes leaves that new file, with all of the store in it: the first write of the next one removes those beside its own store whose process is gone.

**What lasts.** Each of these steps is over before the next begins, and all of them before anything is answered, said or asked of the outside. So after a kill at any moment, and also after a crash of the machine or a power cut, the store is the old one or the new one, whole, and has all that was answered. The first is [played at every step of a write](../../../scripts/corpus/README.md#an-app-that-is-killed). The second follows from that order, which `strace` tells of an app of each language (`scripts/corpus/order.ts`), and from what `fsync(2)` promises: nobody has pulled a plug here. On macOS a flush is `F_FULLFSYNC`, for `fsync(2)` leaves the bytes in a memory of the disk there; what it does for a folder Apple has not written down. The flush of the folder made a request with a small store 0.4 to 2.6 ms longer, and with one of 1 MB by no more than a busy machine hides (measured as [there](../README.md#what-an-app-keeps)). On a Mac of GitHub, a virtual machine with macOS 15, both flushes together took 1.5 ms for a store of 1 KB and 2.5 ms for one of 1 MB, where `fsync(2)` took 0.2 and 1.3 (the median of 200 writes, 2026-12-25). Not promised is anything of

- a disk or a network share that says it has written and has not;
- a folder that the app may write and not read: nobody can flush it, and the store is written all the same;
- a folder whose flush fails, as on a disk that breaks: the store is the new one for everybody by then, so the call is answered as done, and it may be gone after a power cut;
- the log of calls, which is not flushed.

An app in Rust writes nothing where a Mac has a file system without `F_FULLFSYNC`, as a network share: the others take `fsync(2)` there, and Rust's library has no way to ask for it.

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

**The number.** `version` is the number of the format, and this is format 1. A later format is this one and something more. A runtime reads every format up to its own, and writes the lowest that can hold what is there: a program built with a later spec-lang goes on writing files that an earlier one reads, until its world has something for which that one has no form. Nothing is ever put into format 1 under a new key: what a format does not name is refused, never dropped, since whoever does not know a key would lose it.

**Refused**, with exit code 3, and the file stays as it is:

| The file | Message after `error: store <path>: ` |
|---|---|
| holds a state the app does not store: the first in the file | `unreadable: unknown state "x"` |
| lacks a state the app stores: the first in the order above | `unreadable: no state "count"` |
| has a whole number from 2 to 2^53 as its `version` | `format 2, and this program knows 1: build it with a later spec-lang` |
| is anything else but such a document | `unreadable` |

A document has at most 64 arrays and objects one in another. A world that needs more is not written, as one with a larger `Int` is not: `error: store <path>: full`, and the file stays as it is.

The first two ask for a document that is JSON and whose `version` is 1, and go before any look at a value. They are another app of the same program, or another version of this one: what it wrote is not this app's to drop.

## What waits

For an app of a program with events, tasks, timers (`every`, `cron`), deadlines (`after`), kept replies or chance. The meaning is [the world](../../../src/crates/lir/README.md#the-world)'s: an app is that world, moved by the system's clock as `clock.advance` moves it. So what a law was checked for holds of the app too, and the app's world is a function of its commands, their times and what chance gave. No kill changes it, and no time spent switched off.

**Time.** `now()` is the time since 1970-01-01 00:00 UTC by the system's clock, in whole milliseconds, and never less than the store has seen. A new store begins at that time: a timer is due at its first time after it, and a place of the initial world has been where it is since then. Whatever is due is done before anything else happens, the first first. It sees **the time it was due** as `now()`, however late it is, and each due time comes once: a day switched off is 24 runs of `every(1h)`, not one and not none.

**A turn** is one hold of the exclusive lock: read the file and the clock, commit, write once, let go. Killed before the write, nothing of the turn happened, and the next turn does it; after it, all of it did. So a delivery, a step of a task with its journal, a kept reply and what they changed are never apart. A turn ends after 10,000 calls, and the next goes on; a command whose rule had no room in it comes in the next. Of what is ready it takes the first, never a drawn one. One that changed nothing but the time and the number of commits is not written before the file is a minute behind, since it will be done again, the same: an idle `serve` with `every(1s)` writes once a minute. Nobody sleeps with the lock.

| | Does |
|---|---|
| a command | reads the clock once, for what is due and for its rule; does what is due, its rule, then all that is ready, and ends. A refusal undoes the rule alone. A run that sleeps until its next attempt stays in the store. A rule that only reads takes the shared lock and writes nothing, unless something is due, ready or not sent |
| `<bin> serve` | stays: a turn, then sleep until the next due time, 1 s at most, and look at the clock and the file again. So it sees what another process wrote, a clock that was set and a machine that slept. It takes no arguments, and `--help` lists it last. Only an app in which something can fall due has it |

SIGINT and SIGTERM end `serve` with exit code 0, after the turn under way and its lines. Those are taken out of the store first, for which it waits up to 30 s where others have it. It listens before it tries for its place, `<path>.out.lock` (Lines, below); while it still starts they end it as they end any process, and nothing was written yet. It does not give up on the lock of the store, however long others hold it. For its place it waits 30 s and then ends with 1, `error: Contended`; asked to end meanwhile, it ends with 0. An unreadable store ends it with 3. One that takes no write, for a full disk or too many open files, does not: it tries again each second, and does what is due when there is room. A standard output that nobody reads any more ends it with 1, `error: standard output is closed`, and what was not sent stays kept.

**Lines.** What a command's own rule says is its answer, sent after the write as ever and before any other line. Every other line is kept in the file, by the write of the commit that said it, until it was sent. Who sends holds `flock` on `<path>.out.lock`: `serve` as long as it lives, so a second one waits for it and does nothing meanwhile; else a command that finds it free. A command tries for it, and lets go when no line is left, only under the store's lock. The sender writes the kept lines at once, in order, without the store's lock, then takes them out in a turn. **No line is lost, and one comes twice only when the process is killed between those two, or told to end while the store takes no write, or while others have it for 30 s.** A server that said one line and was killed (SIGKILL) at a moment drawn evenly from the 40 ms after it said that line twice in 23 of 300 kills in Rust, 26 in C++, 34 in Ruby and 42 in TypeScript, and lost none; so the two are 3 to 6 ms apart (Linux, ext4, a machine under load, 2026-12-25; a few took longer than the 40 ms, which makes it a little more). Of servers that say something once a second and are killed at any moment, one in 180 to 330 repeats its last lines; of those that say it ten times a second, ten times as many. No output can do better: a terminal does not say what it has shown. So a line that must count once carries a number, as those of `src/corpus/app-remind` do. Where the store does not let go of the lines that were sent, whoever stays keeps count of them and sends none again.

**Catching up is seen.** When what is due does not fit into one turn, the app says so on standard error at the end of the first, `catching up: due since 2025-12-23T00:00:01.000Z`, and when it is done, `caught up: 86400 done`. How many there will be nobody knows before: a deadline can follow from any of them.

**In the file**, after the app's states: `"kernel":{"code":{..},"lines":[..],<states>}`, the states of the module `kernel` by the table above and in its order, but for those that follow from others: who is first in the queue, and which runs live, sleep or wait, is made again when the file is read ([The runs at hand](../../../src/crates/lir/README.md#in-the-lir)). A state of the program called `kernel` goes by its whole path. An app in which nothing waits has none of it, also when it stays as a [server](../../http/README.md) does: its store is that of any app, and a line that a request says is sent after the write and is in no file.

**By names, for the next version.** The file outlives the program that wrote it, so nothing in it goes by a place in the source: a variant, a parameter and a rule stand there by their names, and so does a timer. `"due_next":[["shop.back_up every(2h)","1766455200000000000"],..]` has for each when it is due next. The name is the rule, by its whole path, and the trigger with the values of its arguments as `show` writes them, so a constant and its value are one: `every(shift)` is `every(90min)`. Of two that are alike in all that the second is `shop.back_up every(2h) 2`. What the next version finds:

| The next version | What happens |
|---|---|
| has the timer | it goes on, wherever it stands in the source now |
| has one that the file does not know | it begins as in a new store: due at its first time after the `now` of the file, and each time from there on comes once |
| has it no more | it is gone, also when a time of it was due and had not come |
| has it with another span, or its rule by another name | both: the old one is gone, and the new one begins at the `now` of the file |
| has the first thing that waits, so the file has no `"kernel"` | that begins now, by the clock, as in a new store |
| has nothing that waits any more | refused, `unknown state "kernel"`: what waits in it is not this version's to drop |
| has a task, an `@idempotent` or a flow with `after` more or less | refused by the name of the state, `no state "shop_send_runs"` or `unknown state "shop_send_runs"` |

**The journal** of a run is what its attempt has done so far, so that whoever goes on with it does none of that again ([Tasks](../../../src/crates/lir/README.md#tasks)). It is there while a run waits for a call to the outside; an attempt that waits for none ends in the turn it began in, and its journal with it. An entry is an object, in ascending order of `step`:

| Key | Holds |
|---|---|
| `step` | the place of the step: its number; in a branch of an `all` or a `race` after the numbers of that block and of the branch, `[1,0,2]`. A look at a state is `-1`, `-2` and so on; the beginning of a block is `-1` behind the block's number |
| `site` | where in the program it stands, `"parcels.bring#2"`: the task whose text it is in, and its number there. It says of which type the value is, and only the body a run began with has it (`code`, below) |
| `ok` or `fails` | what it gave; or the error, its name alone or `{"Lost":{"why":"strike"}}` with its data, in a list where the error is not declared |
| `began` | in place of `site` and `ok`: the time at which a block began |

**Calls that are out.** `"calls":[..]`, before `lines`, only in a program whose tasks call somebody outside. In the order in which the runs came to them:

| Key | Holds |
|---|---|
| `run` | the task and the number of its run, `["parcels.bring",4]` |
| `step` | which step of it, as in the journal |
| `call` | the operation, `"http.call"` |
| `args` | its arguments, an object by the names of the parameters |
| `by` | the number of the process that makes it, `null` while none does |

**A run finishes on the body it began with** ([22](../../../docs/idea/22-lifecycle.md)). `code`, which only a program with tasks has, holds for each task of which a run lives `"parcels.bring":["9f3c0a71d25be846",3]`: a hash, and the number of the first such run. The hash is of what a pass evaluates by itself (`print::pass` of the LIR): guards, body, `@retry` and `@within`, with every `fn`, constant, claim and type they reach. A rule that a step calls is not in it, since a pass has of it what it gave: it may be mended meanwhile. Where the hash is another, the app ends with exit code 3, leaves the file as it is, and says the way out: `error: store <path>: run 3 of "parcels.bring" was begun by another version of this program, which can finish it`. That version's `serve` does, or a command of it when the run is due.

**A call to the outside** happens for somebody who is no part of the file, so it is never made with the lock. A turn goes as far as every run gets, and writes down the calls that they come to; then it lets go, a command says its answer, and all of them go out at once, 32 of a process at most, and each reply is journalled in a turn, together with all others that are there by then. **No kill loses a reply that was journalled, and one repeats at most the calls that were out**, with the same arguments and the same key: `<task>/<the run's key>/<step>`, the numbers of a step joined by dots, `parcels.bring/7/1.0.2`, and the number of the store, which is its `seed`, for two stores may have a run of the same key. A later attempt of the run does every step again, under the same keys, also when what it asks with has changed meanwhile, a body with the time in it: so whoever takes such calls is asked to answer a key that it knows as it did before. For `http.call` the number is that of the same call in each attempt, for the check refuses a program where it cannot tell that (`E-OPEN`). **An update of the app may change it for a run that begins after it.** One that lives is safe from that: with one more step the body of its task has another hash, and the new version refuses the store, as above. But who starts the task again with the same key, for it had failed for good, begins a run of the new text, and with one more step before the call that asks under another number: whoever was asked before the update is asked anew. Where money moves, give the call a key of its own ([023](../../../docs/decisions/023-a-call-is-known-by-its-number.md)). Of an operation whose library names no key, by `@known_by` of [`vocab`](../../vocab/README.md), nobody asks that.

- **What decides.** A run waits until none of its calls is out, and then goes on with all of them in the order of its branches. So what it does follows from the replies, never from which came first. In a `race` arrival is the meaning: a run goes on at each reply to one of its branches, and when its time is over. An `all` of which a branch has failed does not wait for the branches behind it. A call that the run needs no more is taken out, and its reply is dropped.
- **When a reply counts.** After whatever is due and, with all that it makes ready, before the call that the turn is made for: a `race` whose time was over is a `Timeout`, though the reply lies there.
- **Who makes it.** A process that makes calls has a number: the lowest `n` for which it gets `flock` on `<path>.call.<n>.lock`, exclusively and without waiting. It is created when missing, never deleted, and held until the process ends, which lets go of it however it ends. A turn that finds a call `by` another number tries for that lock. Whoever does not get it leaves the call alone, for its maker lives; whoever gets it knows that the maker is dead, lets go and makes the call itself. A call that nobody makes is something ready: a rule that only reads does not answer beside it, but in a turn that takes it.
- **Who waits.** A command stays until the calls that it makes are answered and nothing is ready. `serve` told to end makes no new call, waits 5 s at most for those that are out, and leaves the others to the next one.

**A reply** is held against the type that the operation gives, as arguments are against those of its parameters before anything of the turn is written: one that is not of it is a stop.

**Chance.** `random.int` and `random.token` are the system's, new at each call. `Id.fresh()` is the world's: a seed of 53 bits drawn when the store begins and a count, both in the file, so no two are equal.

**A stop**, a broken claim, ends the app with exit code 1 wherever it happens, also in what waits; but one of a request to a server is its answer. Nothing of that turn is written, so the next one comes to it again: the app stands still until a version of the program is there that does not break the claim, and loses nothing.

**Without `@store`** all of it is in memory, as long as the process lives.

**Refused** when the app is built, `E-UNSUPPORTED` at file and line: a timer whose rule is not among the app's, since the app moves the time past it; a command `serve` of the program's own; a task in an app without `@store`, since a kill would lose which of its steps were done; a command that is a task, since nobody says what it answers while its run sleeps; a task that waits for the run of another, which can take longer than a turn, since the store has no journal.

**In a test from outside**, `<BIN>_CLOCK` names a file that says the time in place of the system's clock: milliseconds since 1970 in digits, read at each look. The corpus judge [kills an app](../../../scripts/corpus/README.md#an-app-that-is-killed) at drawn moments by it, and asks the engine for the same world.

## An old file and a new version

A program that has another state than the one that wrote the file refuses it, and so does one whose record has another field. Nothing moves the data over yet; by hand it goes. Stop the app, keep a copy, and let the new version make one call in an empty folder: the file that it begins there shows what it wants. Then write that into the old one.

| In the new version | Write into the old file |
|---|---|
| a state more | its first value: `"days":0`, `[]` for a map |
| a state less | take its key out |
| a state with another name | the new key with the old value |
| a field more in a record | the field in each record, `"note":null`, `"size":1`; also where the type has a default for it |
| a task, an `@idempotent` or a flow with `after` more, beside others that wait | under `kernel` its list, empty, by the name in the message: `"shop_send_runs":[]`. Not what the new file has there: that is the call you made for it |
| the first task that calls somebody outside | under `kernel` also `"calls":[]`: without it the message is `unreadable` alone |
| a timer more, less or with another span; the first thing that waits | nothing, [What waits](#what-waits) |

`sold` is `cups_sold` now, `days` is new, and an order has a `note` and a `size`:

```ts
const file = JSON.parse(await Bun.file("shop.json").text());
file.cups_sold = file.sold;
delete file.sold;
file.days = 0;
// An entry of a map is the record alone, or its key and the record: the table of The document says when.
for (const entry of file.orders) Object.assign(Array.isArray(entry) ? entry[1] : entry, { note: null, size: 1 });
await Bun.write("shop.json", JSON.stringify(file));
```

The next call says whether it was enough: a file that is not yet right is `unreadable`, by the name of a state where one is missing, and stays as it is. A run that is under way when its task changes is finished by the old version, before anything is moved.

## A library that calls the outside

A task asks an operation of kind `task` of a library's handler. In an app the library's runtime makes that call, if its `runtime.conf` has `serves = <handler>`; without it the app is refused, `E-UNSUPPORTED`. `cli` calls it when the turn has let go of the lock, up to 32 at once, and it may take its time:

| Language | The runtime has |
|---|---|
| Rust | `pub fn call(name: &str, key: &Key, args: Vec<Data>) -> Option<Data>` in `mod.rs`, called on a thread of its own. `Key` is that of `rt::live` |
| TypeScript | `calls` in its `rt.Library`, by the operation: `{ "slow.say": (key, args) => Promise<rt.Came> }` |
| Ruby | `serves?(name)` and `call(name, key, args, gives)` of its module, called on a thread of its own; `gives` is the type of the answer |
| C++ | `std::optional<rt::Data> call(std::string_view name, const rt::meta::Key& key, const std::vector<rt::Data>& args)` in the namespace `module` of the file `entry`, called on a thread of its own |

`name` is `slow.say`. The `key` has `run`, `parcels.bring/7/1.0.2`, and `store`, the number of the store; it is the same whenever this call is made again. With `calls = <dir>` in `runtime.conf` all that makes calls stands in that directory, the `mod.rs` or the `entry` with `call` too, and only an app that comes to such a step gets it; in Rust a `Cargo.toml` with its `Cargo.lock` and `config.toml` there names the crates that it needs. It gives the value, or nothing where the call was lost: then the step fails with the error of the operation's `@fails`. One that throws, or panics, is lost too, and says why on standard error. [`src/libs/slow`](../../../src/libs/slow/README.md) is a whole one in every language.

## Limits

- A project in Ruby is printed without a `Gemfile.lock`. Its `Gemfile` names one version of each gem, those that a gem brings along too, and no sum of their files. `bundle lock` in the project writes the lock with the sums, and with `BUNDLE_FROZEN=true` a lock that is not right ends `bin/check` in place of being mended.
- The lock of a Rust and of a TypeScript project is printed. Cargo holds to all of it: another version, source or sum ends the build. Bun ends it for a package that is missing in the lock and for another version of one that `package.json` names. What those bring along it installs as the lock has it, also a version that they do not ask for, and it asks for a sum when it loads a package: not for one that lies in `node_modules` or in the cache of the machine. In a new clone `BUN_INSTALL_CACHE_DIR=<an empty folder> bin/check` asks for every sum; `bun install --no-cache` does not (Bun 1.5.0). Bundler does not ask for the sum of a gem that is installed.
- The manifest's shape is each printer's own data; the LIR fixes what it carries, not how a runtime reads it. The four runtimes were lifted from the todo POC's hand-written backends, so a second `cli` program will find what they lack.
- A state added, renamed or taken away makes the old file one of another version: refused by name, and nothing here moves it over; [by hand](#an-old-file-and-a-new-version) it goes. A task, an `@idempotent` and a flow with `after` have a state each in `"kernel"`, so it holds of them too, but for the first thing that waits in an app.
- A timer that is new to a file is due from the `now` of the file on, not from the day it was written: `every(1s)`, new to an app that nobody has asked for a month, has a month to catch up.
- A task that waits for the end of a run it calls is refused by every printer. Its journal needs an entry that format 1 has not, so it will be the first of format 2.
- A `Shape` of the app model is what a store can hold: a state of another type (`Float`, `Bytes`, a number with a unit that is no money) refuses the app with `E-UNSUPPORTED`.
- A clock that was wrongly far ahead has done every due time up to there, for good. `now()` then stands still, and nothing falls due, until the real time has caught up.
- Catching up takes as long as it has calls, before the first command answers. The app of `src/corpus/app-remind` with two reminders, in TypeScript, takes 0.5 s of processor time for a day of `every(1s)` and 1.8 s for a week, 604,800 calls: some 3 µs a call, so a `list` takes longer than a few seconds from about a million on (measured once, on a busy machine).
- A stop (a broken claim, a `?hole`) in something that waits ends the app, and its turn is not written: the next start meets it again.

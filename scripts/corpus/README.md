# The corpus judge

> **Status `As of 2026-12-21`.** Judges the engine, the LIR evaluator and four printers. Each reports a digest of what every passing check saw, and the judge compares them.

`src/bin/corpus` runs every check of every program of `src/corpus/`, of the suite of each library that has one (`libs/text/tests` is `libs-text`) and of every POC in `pocs/` on the engine, on the LIR evaluator and on each printer's code, and compares them check by check with the engine ([decision 009](../../docs/decisions/009-one-compiler-any-language.md)). `src/bin/corpus --help` has the options.

A side is the engine (`spec-lang test --json --digests`), `lir` (`spec-lang lir --eval --json --digests`), or a target: `rust`, `ts`, `ruby`, `cpp`. `--target mixed` is no printer but [the apps of all of them on one store](#one-store-four-languages).

## What a side reports

One JSON object per check, on its own line of standard output, in any order; the engine's are the `result.checks` of its [reply](../../src/README.md#the-reply):

| Field | Is |
|---|---|
| `"check"` | the declaration's path; `<path> case[<i>]` for row `i`, from 0, of a `@cases` table |
| `"status"` | `"pass"`, `"fail"`, `"blocked"` |
| `"digest"` | when the status is `pass`: 16 hex digits, below |

Two sides agree on a check when their statuses and their digests are equal; a passing check without a digest agrees with nothing. Other fields are ignored.

## What a program says about itself

Four files beside its source, all optional, blank lines and `#` comments left out:

| File | A line | Says |
|---|---|---|
| `expected.tsv` | `<check>` TAB `fail` or `blocked` TAB `<code>` | the engine must end this check so, with this code. Every check it does not name must pass, or be blocked by `B-FOREIGN`; one at least has to run, for of a program whose checks are all blocked nothing is compared |
| `refused` | `<side> <code>` | this side (`lir` or a target) must refuse the program, with this one code; every other side must take it |
| `warns` | `<code>` | the program carries this warning because of what it pins, as a value nobody reads where only its evaluation counts. Any other warning, and a line whose warning is gone, stops it |
| `runs.txt` | below | what its app does at a shell, in every target that takes the program |

A name `expected.tsv` holds that is no check of the program, a line of another form, and a side that takes a program it must refuse are errors. `--fix` takes such a line of `refused` out when nothing else is wrong, and judges that side.

## What an app does

Checks never meet what a library's runtime does for an app: its arguments, its store, its exit code. `runs.txt` says it, and each target's app, printed and built by its own `bin/build`, must do it byte for byte. All of them against the same bytes, so what one stores every other reads.

| Line | Means |
|---|---|
| `bin book-shelf` · `store .shelf.json` | at the top: the executable, and the file its store is |
| `app rust ShelfRust` | at the top, for each target: the app that is printed for it. With a code behind it, `app rust RemindRust E-UNSUPPORTED`, the app must be refused with that one, though the program's checks are not |
| `# case: <name>` | starts a case, in a new empty directory |
| `$ ["add","x"]` | a call with these arguments, a JSON array |
| `> text` · `! text` | the call's next line on standard output, on standard error; none means that nothing is written there |
| `~ E-CLAIM` | the call's one line on standard error is `error: E-CLAIM: ` and a message, which each language words for itself |
| `? 3` | the call's exit code; 0 where the line is missing |
| `^ calls ask slow.say` | the call is killed as soon as the file `calls` of the case's directory has a line that begins with `ask slow.say`; its exit code is 137 then |
| `+ {"rule":..}` | the next line that the call adds to the log which `& BOOK_SHELF_LOG=<path>` names. At the end of a case the log, the store and what stands beside it are their owner's alone |
| `& NAME=value` | sets a variable for every call after it in the case |
| `@ 1766448000000` | sets the app's clock, `<BIN>_CLOCK`, for every call after it: milliseconds since 1970 |
| `< text` | writes the store: the text and a line feed |
| `= text` · `= absent` | the store holds exactly the text and a line feed; there is no file |
| `>j` `!j` `<j` `=j` | the same, with the text as a JSON string literal |

**What an earlier build left.** A program whose app has a `@store` needs a case that begins with a store of the form that is out there (`<`) and holds what a call makes of it (`=`), or it is refused; and when the store that an app leaves has a `kernel`, for something waits, both must have one. So a new build reads what an old one wrote, and writes what an old one reads, in every language. A `=` line that has to change is a store that nobody can open any more: change it only with the version of the store.

These are the lines of the [parity suite](../../pocs/todo-app/parity/README.md) of the to-do app.

## An app that is killed

`kills.txt` beside a `runs.txt` says that nothing is lost when the app is killed (`kills.ts`). The app has a clock that the judge moves. In each round the clock goes on, `serve` begins, dies at a drawn moment or lives on, and one of the calls is made, one of five with a `SIGKILL` after a drawn time, one of five with a `SIGKILL` as soon as a call to the outside is out, or two calls at once. In some the clock is set back first, by up to six seconds, a question is asked, and it is put right again. Of a call that was killed the app is asked whether it was done: what it answers must be the engine's world with that call or the one without. A call to the outside that was out is made again by whoever comes next, and may be over only after they have answered, so the app is asked again until it is at rest: it says the same twice, no call is out and its file stands still. What it says then is wrong or right, however long it took. One whose call stays out for a minute while nothing changes gives no answer, and the judge says that. Of two at once it must be the world with either first. At the end `serve` alone must do and say all that is due, and end with 0 when it is asked to. An app that gives no answer for a minute, or goes on for a minute when it is asked to end, is wrong, and the judge ends it: it may say the same line for ever. It is asked once it has its place, `<store>.out.lock`: before that it still starts, and a signal ends it as it ends any process. The apps of all languages on one store (`--target mixed`) are asked for one thing more: a `serve` that waits for the place of another ends with 0 too.

| Line | Means |
|---|---|
| `rounds 40` | how many calls are drawn |
| `due ^\d+: ` | a pattern of the lines that something due says, and no answer to a call has; without it none is said |
| `outside SLOW_LOG` | a variable: it names the file in which a library writes `ask <operation> <key> <arguments>` for each call to the outside that it makes. After a kill one is made again when it was out in the file, with the same arguments; one whose reply was in the file never, and without a kill none |
| `serve ["serve","--port","0"]` | how the app is called to stay, where that is not `["serve"]` |
| `attempts calls.one_refuses 2` | a task whose runs make so many attempts: each may ask its calls again, under the same keys and with other arguments, also when a reply was in the file |
| `call ["add","tea","2"] add("tea", seconds: 2)` | one that can be drawn, as a shell has it and as a test says it. The first line of all is such a one and is never refused; what it makes wait is due within a minute |
| `request ["POST","/items","{\"ms\":5}"] ask(ms: 5)` | one that can be drawn, as a request to the server: its method, its path and its body. It is killed with the server |
| `ask ["list"] list()` | one that only reads; together they show the states |

The engine's world is `spec-lang run <program> '<the statements>'`. Every line of `due` that it has must be in the output, in the engine's order; after a kill the app may go back to one it has said, once for each kill. What is drawn follows from a seed, which a failure names with the statements so far; which moment of the app a kill meets does not.

### One store, four languages

`--target mixed` (`mixed.ts`) builds the app of every language and plays `kills.txt` with all of them on one store: each call and each `serve` is that of a drawn one, so every language goes on from what another left, also from what it left when it was killed.

Then no moment is left to chance (`every-kill.ts`). The first call is made, a minute passes and it is made again, which does what fell due, answers and says lines. `strace` ends the app in that call as it comes to its first system call that writes, renames, flushes or locks; the others then go on, and the store and the lines must be as the engine says, with the call or without it. The same from the same store at its second, and so on until the call ends by itself. What the outside is asked is judged each time as above. Each language is the one that is killed in turn.

No kill shows what a power cut leaves, for what the system was given is there after a kill. So `strace` also says in which order an app calls it (`order.ts`): the new store is written, flushed, renamed over the old one and its folder flushed, in every turn, before any process of the app says a line. And where one of these fails by its hand, the call is done and says so, or neither, and leaves no file behind.

At last each app answers a question while somebody else holds the store's lock shared, as a rule that only reads does: readers do not wait for each other. One that stays while its store takes no write, for a folder is in the way of the file that it would write, is there still, has done little meanwhile, and does what fell due when that is gone. A server that is told to end when it has said a line, and another process has the store, waits for it: the line is out of the store when it is gone. And a server that is asked to end while its calls to the outside are out ends with 0 when they are answered, and the next asks none of them again.

## The digest

What a passing check saw, so that two sides agree on values and not only on verdicts. It is FNV-1a, 64 bits, over the UTF-8 bytes of the lines below, each line ended by one line feed (`U+000A`), written as 16 lowercase hex digits with leading zeros.

| Check | Lines, in this order |
|---|---|
| `@cases` row on a `fn` | `<reply>`: what the call gave |
| test | one *run* |
| `@cases` row on a test | one *run*; then `<reply>`: the value the test's body gave (`()` without one), or its refusal |
| property | the *run* of run 0, then of run 1, up to the last |
| law without a `Trace` | for run 0, then run 1, up to the last, which is run 0 where the law has no parameter: `<name> = <value>` for each of its parameters, in declared order |
| law over a `Trace` | for trace 0, then trace 1, up to the last: `<step>` for each call of the trace; the *world* after the last call; then, for each set of the law's other parameters the trace is judged with (eight; one, empty, for a law without any), `<name> = <value>` for each of them, in declared order |

- A *run* of a test is: `<name> = <value>` for each of its parameters, in declared order; `<reply>` for each `->` step, in the order they are evaluated, a step inside a loop once per turn; then the *world* at the end.
- The *world* is `<state> = <value>` for each state of the program, in the order of the LIR's `states`; `<state>` is the qualified name (`todo.board.tasks`).
- `<value>` is `show(value)`: what `"{x}"` prints for anything but `Text`, and `Text` in quotes with escapes (`src/crates/lir/src/eval/show.rs`). `<reply>` is `show` of the step's value, or `fail Name` / `fail Name(data)` when it was refused. `<step>` is `show` of the `Step`: `board.add("milk") -> Ok(1)`, `board.done(9) -> Err(fail NotFound)`.
- A trace that is dropped, because the law is false of its drawn start for some drawn parameters, gives its lines like any other.
- The calls before a trace's start world, the steps of a `@given` parent, asserts, and the runs a shrinker makes give no lines.

| Bytes | Digest |
|---|---|
| none | `cbf29ce484222325` |
| `true` LF | `8c178da7271cb65d` |
| `n = 2` LF `fail Missing` LF `board.next_no = 3` LF | `ac781f2d3272f319` |
| `t = "é😀"` LF | `c3246ce1a0f63f07` |

## What a printed project does

| Command | Does |
|---|---|
| `bin/test [option]...` of a program's own project | compiles what it must, runs the checks, prints the lines above; exit 1 when a check fails |
| `bin/build [<name>]...` of a batch project | compiles the named programs, or all; goes on past one that fails; exit 0 only when each built |
| `bin/test <name> [option]...` of a batch project | runs one program that `bin/build` built, as its own `bin/test` would |

`--shard <i>/<n>` runs the checks whose index `k`, counted from 0 in reported order, has `k % n == i`, in one process on one core; anything but `0 <= i < n` is a usage error, exit 2. `--seed --runs --traces --steps --prefix` are `spec-lang test`'s.

A batch project holds each program under `<name>/`; every other file is shared and its bytes do not depend on which programs are there (`Printer::batch`, `src/crates/lir/src/target.rs`). A result is kept under the hash of the program's files, the shared files, the target's toolchain and how the target is read (`strict.ts`), so a program is built again only when one of those changes.

## What a strict reader says

A program can behave right and still be one that nobody would take. So each is read as the `bin/check` of a printed project reads it (`strict.ts`), with the app of one that has a `runs.txt`, and a program with an error or a warning does not agree:

| Target | Read by |
|---|---|
| `ts` | `tsc` over the programs that are due, 60 at a time, for all at once need more memory than Node gives a process; `biome check --error-on-warnings` for each. Both at the versions of the printed `bun.lock`; the first time `bun install` fetches them |
| `rust` | `cargo clippy -- -D warnings`, once for all that are due |
| `cpp` | `clang-format --dry-run --Werror`. A batch is printed without a layout, which takes longer than to compile it, so each program is printed once more, alone |
| `ruby` | Ruby itself, which compiles every file with its warnings on |

What it costs stands under `build` in `--times`.

## Time

| What | How |
|---|---|
| order | the longest run first, by the CPU seconds of the last run (`tmp/corpus/results/costs.json`), so that a long program runs beside short ones |
| shards | a program whose last run was long is run as several `--shard`s at once |
| limits | what ends a command, with all it started; the side's problem says which one it was |
| … of the processor | 180 s for a run, 3,600 s for a build, all its processes added up: `no answer in <n> s of processor time`. A busy machine takes nothing from it |
| … of memory | 8 GB for a run, all its processes added up, looked at twice a second: `no answer in <n> GB of memory`. A build has no such limit |
| … without the processor | 60 s by the clock, 300 s in a build, in which it used less than 0.1 s: it waits for what does not come |
| … by the clock | 1,800 s, 7,200 s for a build, for a command that gets on but too slowly: `the machine was busy`. What it ended is `not judged`, as is every side of a program whose engine was: no disagreement, but the judge does not exit 0 either |
| `--times` | CPU seconds per side for printing, building and running, and each side's longest runs. A result that was already known costs nothing and is not in it: add `--force` |

## Whether the same question gets the same answer

`src/bin/same <binary>` asks another binary of the toolchain, one built before a change, and the one of now to test every program of the corpus, every POC and every program of `golden/`, and compares the whole replies byte for byte, digests and diagnostics with them. The one of now is asked once with one thread and once with four. Nothing in the gate has the binary from before, so whoever makes the interpreter faster runs it. It samples a fifth of what `test` does; `--full` samples all of it.

`src/bin/same itself --verbs` asks the one of now twice: in two processes, on one thread and on four, with no place to keep a result in. What an answer takes from an address in memory, from the order of a hash map or from which thread was first is another one the second time. The leg `same` runs it. It asks what each verb says that can be asked without changing the program ([`verbs.ts`](verbs.ts)):

| Verb | Asked |
|---|---|
| `test` | with digests; with the search for mends; `--coverage`; `--mutate`; as text, of which the end is compared: the mends, the verdict and the counts, without the time |
| `edges` | each `fn` and each rule |
| `fill` | each hole |
| `diff` | against the same program with one bound, number or sign another |
| `edit` | with `--dry-run`: one name another; one `fn` or rule with a bound, number or sign another |
| `land` | in a repository of its own under `tmp/`, whose one commit is the program and whose files are that other one |
| `retrace` | a log that calls each rule three times whose arguments are numbers, texts or truths. Each call is said to have replied nothing, so where a rule replies something the app was wrong |
| `laws`, `ask`, `prove`, `story`, `lir`, `lir --eval`, `view` with its diagrams | the whole program |
| `build` | the checks of every program in every language: each file is compared |

The leg `same-few` asks the same of three programs, on 2, 4 and 8 threads, before a landing that changes how runs are made or put together. Each of the three gave another answer once. Asked five times of the toolchain before that was mended, the three showed all three mistakes every time; what no program of them does it cannot show, and CI asks the whole.

That one process says the same however it works something out is asked by the leg `rust-closures`.

## Limits

- Agreement is of statuses and digests: a diagnostic's code and message are compared for the engine alone, through `expected.tsv`.
- A digest says that two runs differ, not where; run the check on both sides to see.
- `same` does not ask `init`, which writes, `run`, which needs a call, nor `bench`, whose answer is a time. For a person `test` prints a red check when it is known, so with many threads the order of those is another each time, and with it which of two that fail alike is told in full; only what stands behind them is compared. Two processes can agree by chance. The questions of `LEFT_OUT` in [`verbs.ts`](verbs.ts) are not asked at all: each took more than 60 s of processor time on a runner. Any other that gets no answer in 180 s makes the leg red, so a hang shows, but not one of a question on that list.
- CPU seconds count the processes of a command's group. A daemon that outlives it, such as a compiler cache, is not in them, and they are read from `/proc`: on a system without it only the clock ends a command.

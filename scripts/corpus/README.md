# The corpus judge

> **Status `As of 2026-12-21`.** Judges the engine, the LIR evaluator and four printers. The engine and the LIR evaluator report no digest, so digests are written by the printed projects that have them and compared with nothing yet.

`src/bin/corpus` runs every check of every program of `src/corpus/` and of both POCs on the engine, on the LIR evaluator and on each printer's code, and compares them check by check with the engine ([decision 009](../../docs/decisions/009-one-compiler-any-language.md)). `src/bin/corpus --help` has the options.

A side is the engine (`spec-lang test --json`), `lir` (`spec-lang lir --eval --json`), or a target: `rust`, `ts`, `ruby`, `cpp`.

## What a side reports

One JSON object per check, on its own line of standard output, in any order:

| Field | Every side but the engine | The engine |
|---|---|---|
| name | `"check"`: the declaration's path; `<path> case[<i>]` for row `i`, from 0, of a `@cases` table | `"decl"`, `"kind"`; rows of one `@cases` table are numbered in the order they are reported |
| `"status"` | `"pass"`, `"fail"`, `"blocked"` | the same |
| `"digest"` | when the status is `pass`: 16 hex digits, below | the same |

Two sides agree on a check when their statuses are equal and, where both give a digest, their digests are equal. Other fields are ignored.

## What a program says about itself

Two files beside its source, both optional, blank lines and `#` comments left out:

| File | A line | Says |
|---|---|---|
| `expected.tsv` | `<check>` TAB `fail` or `blocked` TAB `<code>` | the engine must end this check so, with this code. Every check it does not name must pass, or be blocked by `B-FOREIGN` |
| `refused` | `<side> <code>` | this side (`lir` or a target) must refuse the program, with this one code; every other side must take it |

A name `expected.tsv` holds that is no check of the program, a line of another form, and a side that takes a program it must refuse are errors.

## The digest

What a passing check saw, so that two sides agree on values and not only on verdicts. It is FNV-1a, 64 bits, over the UTF-8 bytes of the lines below, each line ended by one line feed (`U+000A`), written as 16 lowercase hex digits with leading zeros.

| Check | Lines, in this order |
|---|---|
| `@cases` row on a `fn` | `<reply>`: what the call gave |
| test | one *run* |
| `@cases` row on a test | one *run*; then `<reply>`: the value the test's body gave (`()` without one), or its refusal |
| property | the *run* of run 0, then of run 1, up to the last |
| law | for trace 0, then trace 1, up to the last: `<step>` for each call of the trace; the *world* after the last call; then `<name> = <value>` for each parameter of the law but the trace, in declared order |

- A *run* of a test is: `<name> = <value>` for each of its parameters, in declared order; `<reply>` for each `->` step, in the order they are evaluated, a step inside a loop once per turn; then the *world* at the end.
- The *world* is `<state> = <value>` for each state of the program, in the order of the LIR's `states`; `<state>` is the qualified name (`todo.board.tasks`).
- `<value>` is `show(value)`: what `"{x}"` prints for anything but `Text`, and `Text` in quotes with escapes (`src/crates/lir/src/eval/show.rs`). `<reply>` is `show` of the step's value, or `fail Name` / `fail Name(data)` when it was refused. `<step>` is `show` of the `Step`: `board.add("milk") -> Ok(1)`, `board.done(9) -> Err(fail NotFound)`.
- A trace that is dropped because its start was never lawful for the drawn parameters gives its lines like any other.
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
| `bin/test [option]...` of a program's own project | compiles what it must, runs the checks, prints the lines above |
| `bin/build [<name>]...` of a batch project | compiles the named programs, or all; goes on past one that fails; exit 0 only when each built |
| `bin/test <name> [option]...` of a batch project | runs one program that `bin/build` built, as its own `bin/test` would |

`--shard <i>/<n>` runs the checks whose index `k`, counted from 0 in reported order, has `k % n == i`, in one process on one core; anything but `0 <= i < n` is a usage error, exit 2. `--seed --runs --traces --steps --prefix` are `spec-lang test`'s.

A batch project holds each program under `<name>/`; every other file is shared and its bytes do not depend on which programs are there (`Printer::batch`, `src/crates/lir/src/target.rs`). A result is kept under the hash of the program's files, the shared files and the target's toolchain, so a program is built again only when one of those changes.

## Time

| What | How |
|---|---|
| order | the longest run first, by the CPU seconds of the last run (`tmp/corpus/results/costs.json`), so that a long program runs beside short ones |
| shards | a program whose last run was long is run as several `--shard`s at once |
| limits | a build has 900 s, any other command 180 s; past it the command and all it started are killed, and the side's problem ends in `no answer in <n> s` |
| `--times` | CPU seconds per side for printing, building and running, and each side's longest runs. A result that was already known costs nothing and is not in it: add `--force` |

## Limits

- Agreement is of statuses, and of digests where two sides give one: a diagnostic's code and message are compared for the engine alone, through `expected.tsv`.
- A digest says that two runs differ, not where; run the check on both sides to see.
- CPU seconds count what a command waited for. A daemon that outlives it, such as a compiler cache, is not in them.

# emit-ts: the TypeScript printer

> **Status `As of 2026-12-22`.** `TypeScript` implements `spec_lang_lir::Printer` for `@target(ts)` and `@target(bun)` ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)). `src/bin/corpus --target ts` agrees on every program that has an LIR, and TypeScript and Biome take what is printed without a warning; the two POCs' `gen/bun` pass their own gates and parity suites. It knows TypeScript and its runtime, never a program or a library by name.

```bash
spec-lang build <project> --target ts --tests --out <dir>   # then <dir>/bin/test: one JSON line per check
spec-lang build <project> --app <name> --out <dir>          # then <dir>/bin/build, bin/check, dist/<bin>
bin/test emit-ts                                            # this crate
src/bin/corpus --target ts                                  # what the printed code does
```

## What it prints

| File | From |
|---|---|
| `src/<module>.ts` | one spec-lang module: its types, constants, `fn`s, rules and laws, each with its `.slg` line |
| `src/patterns.ts` | only where the program has a `re".."`: each as the table the compiler made of it |
| `src/machine.ts` | the world: every state, the effect handlers, save and restore |
| `src/program.ts` | the program as data (`rt.Program`): rules, functions, laws, foreign calls; where something waits, also `kernelTable` |
| `src/kernel.ts` | only where something waits or falls due: the module `kernel` that `lir::expand` makes, printed like any other |
| `src/core.ts` | only where the program uses a declaration of `core` that the runtime does not have |
| `src/app.ts`, `src/main.ts` | an app's manifest as data (`rt.App`), and the entry point |
| `src/lib/<library>/` | copied from `libs/<library>/real/ts/` |
| `src/runtime/` | copied from `runtime/`: of its files those that the rest of the project names something of, and what they import |
| `test/` | the tests, the pretends, every check; `test/support/` is copied from `runtime/` |
| `provenance.json` | which lines of the files above come from which declaration (crate `emit`) |
| `bin/test` | every check, one JSON line each; it runs without `bun install` |
| `bin/check`, `bin/build` | app only: [the gate](../emit/README.md#what-a-printed-gate-asks), and the executable `dist/<bin>` |

| Module | Holds |
|---|---|
| `plan.rs` | names, import aliases, properties: what is decided once, before a file is printed |
| `names.rs` `types.rs` | TypeScript's words and literals; `LTy` as a TypeScript type, `LTy` and `DTy` as runtime types |
| `patterns.rs` `kernel.rs` | the program's patterns; which state, function and rule of the module `kernel` is what |
| `file.rs` `out.rs` | one file being printed: its imports, its lines, where they come from |
| `runtime.rs` | which files of the runtime a project gets: the ones that declare a name another file reads as `rt.name` |
| `code/` | the body of one function: `stmt` `value` `expr` `call` `choice` `compare` `contract` `pattern` `prim` `number` `place` `world`, one concern each; `known`, what TypeScript has narrowed |
| `worlds.rs` | which functions get the world as their first parameter: those in whose text it is read, in a lambda too that they only make |
| `pending.rs` `drawn.rs` | the forms of the LIR this printer refuses by name; how the checks' runner draws a type that few programs have, or that it cannot |
| `support.rs` | the files of `test/support/` that the printed checks import, and no other |
| `decl.rs` `module.rs` `machine.rs` `program.rs` `pretend.rs` `checks.rs` `app.rs` `project.rs` | a function; one kind of file each |
| `layout/` | the text read back and laid out as `biome format` does |

What a declaration does (needs the world, can fail, needs an undo) is read from `spec_lang_lir::facts`; names, scopes, an app's libraries and its manifest come from the crate `emit`.

## Representation

| spec-lang | TypeScript |
|---|---|
| `Int` | `bigint` of 128 bits. Every result is checked where it is computed, `rt.add(no, 1n)`, and one that does not fit stops the check with `E-RUNTIME` before anything after it runs; comparisons are native |
| `Text`, `Url`, `Token` | `string`, counted and ordered by code point in `runtime/` |
| `Time`, `Decimal[s]`, `Money[C]`, `Id`, `Date`, `u8` to `i64` | the `bigint` they are stored as. What is written differently is the type value: `rt.time`, `rt.money(rt.decimal(2), "USD")`, `rt.u8`. Sums of words use the native operator, inside `BigInt.asUintN(8, a + b)`, and so does a shift by a literal number of bits |
| `Float` | `number`. `+`, `-`, `*` and `Math.sqrt` are the native ones; order is `rt.float`'s, one NaN after every number, native next to a literal |
| a decimal nobody rounded | `rt.Exact`: an immutable reduced fraction, `price.times(rate).round(2, "half_even")` |
| `Bytes` | `Uint8Array`, which nothing writes to |
| `Regex` | a `rt.Pattern` of `src/patterns.ts`; `rt.matches(t, patterns.re0)` reads a text once |
| what `try_call` gives | `rt.Attempt<T>`, told apart by `kind`: `Ok` with a `value`, `Err` with an `error` |
| a range of anything but `Int` | `rt.RangeOf<T>`, which knows its type's order |
| record, sum, `Option` | a plain object; a union told apart by `kind`. Variants that share a field share its property |
| `match` | a conditional where each arm is one short value; else a `switch` over the kinds when three or more arms each ask for one variant, or an `if` for each arm. The arm that takes the last variant left has no test |
| `List`, `Array[T, n]`, tuple | a `readonly` array; an index outside an `Array[T, n]` stops `E-CLAIM` |
| `Set`, `Map` | `rt.OrdSet`, `rt.OrdMap`: immutable, ascending, in runs of at most 128 items |
| a declared type | a TypeScript type and, under the same name, an `rt.Type` value: order, show, conform, structure |
| `T where p` | `rt.where(T, claim)`; the claim is a constant, so a write asks for it by name |
| `Atomic[T]` | its `T`: one thread runs, so an order has nothing to say and is not printed |
| a device, `@mmio` | in a test project two properties of the `World`: a record of what its registers hold, and the list of what was written, as [the LIR has it](../lir/README.md#devices). `registers` in `test/checks.ts` changes some of what can be read before a call that a trace draws. An app with one is refused |
| rule | `(w: World, ...args)`; its body in `rt.atomic` only where a refusal could leave a write behind |
| `@memo(size: n)` | `rt.memo`, the last n results by the text of the arguments. A `fn` that takes a function has none and is refused |
| a `var` that has its list for itself ([`Grown`](../lir/README.md)) | `const xs: bigint[] = [];`, and `xs.push(x)`, `rt.putAt(xs, i, v)`, `rt.changeAt(..)`, `rt.takeOut(xs, i)` change it. It begins with `[...ys]` where somebody else may have `ys` |
| any other write to a part | a new value of the root: `w.tasks = w.tasks.update(no, (task) => ({ ...task, title }))`. Each claimed value around the place is asked with `rt.keep`, innermost first |
| `@pre(n >= 0)` | `if (n < 0n) rt.unowed("m.root", "n >= 0");` behind the checks of the parameters: a stop, which no `else` handles |
| `@post(result == old(moves))` | `const oldMoves = w.moves;` before the body, the body's value in `const result`, then `if (result !== oldMoves) rt.unkept(..)` and `return result;` |
| an owned value | the value itself; the world has a property with those that somebody owns, a list |
| refusal, stop, blocked | exceptions `Failure`, `Stop`, `Blocked`; only `Failure` is handled |
| `task` | a function like a rule's, never atomic. Each step goes through the engine: `w.engine.step("Site0", orders.mark, no)`, `w.engine.look(..)`, `all`, `race` |
| a call of a task that has a run of its own | `w.engine.wait("Site2", () => .. start .., (key) => ..)`: what the run comes to; until it has ended the pass ends here |
| `run.attempt`, `run.due`, `run.key` | `w.engine.facts().attempt` |
| a call in a test, where something waits | `engine(w).call(() => orders.place(w, 1n))`: a commit, and then everything it causes |

Values are immutable, so the undo of a rule is the references its states held; nothing is logged. A write copies one run of each map on the way, not the map.

TypeScript refuses a comparison whose answer it has worked out (`l.kind === "Red"` where `l` is known to be `Green`). A program may write one, or call a rule that changes the state after a guard. `code/known.rs` records what the conditions passed so far say, and compares such a value as its whole type: `(w.light as Light).kind === "Green"`.

## The world at run time

A program without events, timers, deadlines, tasks, kept replies, clock or chance has none of this: no engine, no file, plain calls. In any other, `lir::expand` has made states, functions and rules of nearly all of it ([In the LIR](../lir/README.md)); the runtime adds what no function says.

| File | Holds |
|---|---|
| `runtime/src/runtime/kernel.ts` | `rt.Kernel<W>`, the table; `rt.Engine<W>`: what is one commit, what runs next, what falls due |
| `runtime/src/runtime/task.ts` | a pass over a run of a task: the journal, `all`, `race`, a wait for another run, the end of an attempt |
| `runtime/src/runtime/live.ts` | the engine of an app, and `rt.Waits<W>`, what the app hands its library's runtime: the first of what is ready, the time it is told, chance from the system |
| `runtime/test/support/world.ts` | the engine of a test: `clock.advance`, `tasks.drain`, faults, chance from a seed |
| `runtime/test/support/trace.ts` | the engine of a trace: one choice after another, every order drawn |
| `runtime/test/support/faults.ts` | of a law whose tasks call the outside, the traces in which it is planned what goes wrong |
| `runtime/test/support/waiting.ts` | what the checks' runner asks of such a program: seeds, a world that goes on, a trace |

`World` has an `engine`, given by whoever runs the program. An engine says what is its own by overriding: `pick` (which of several comes next), `answer` (how a call to the outside ends), `happened` and `taken` (what a trace records), `newSteps`, `due`, `fire`, `randomInt`, `randomToken`.

An app of such a program has `waits` beside its manifest in `src/app.ts`, and `src/main.ts` hands it to the library: `rt.start(app, program, [cli(waits)])`. What it does with it is [the library's contract](../../../libs/cli/real/README.md#what-waits), in `libs/cli/real/ts/waits/`.

`tests/world.rs` prints every program of `lir/vectors/world` and compares each check's digest with what the model in `lir/vectors/model.py` says: 236 checks, tests and the first trace of each law.

## Layout

`layout/` parses the printed text and lays it out in 120 columns, so what the printer writes needs no indentation, and a project passes `biome check` as built. Text it cannot parse is refused with its line: a bug of this printer. `src/layout/sample.ts` holds every form the printer writes, as Biome 2.6.10 formats it, and must come out unchanged.

A project names TypeScript 7.0.2 and Biome 2.6.10. The largest of `pocs/`, sheet with its 15,300 lines, is read by `tsc` in 0.28 s and by `biome check` in 0.14 s: medians of three on a runner of GitHub with four threads that did nothing else, on 2026-12-25.

## Numbers against vectors

`tests/values.rs` makes a program by hand from each line of `lir/vectors/values.tsv`, which a Python script works out from the definitions: the primitive on literals, on parameters, and the text of a value. The printed functions must give what the line says.

`tests/bodies.rs` does the same for the statements, patterns, calls and start worlds that no source lowers to yet; what each gives is worked out by hand.

## The checks' runner

`bin/test [--shard i/n] [--seed n] [--runs n] [--traces n] [--steps n] [--prefix n]` follows [the judge's contract](../../../scripts/corpus/README.md): a `"digest"` on every passing check, `"why"` on every other, exit 1 when a check fails or is blocked by anything but a foreign body, 2 on a usage error. `bun test` runs the same checks without digests, 60 seconds each at most. With `SPEC_CHECKS_WHY=1` in the environment, `bin/test` says on standard error where in the code it was.

## A library's runtime

`libs/<name>/real/ts/index.ts` exports `const <name>: rt.Library`: `handlers` (real ones, by name), `foreign` (calls by symbol), `calls` (what it asks of the outside, by operation) and `main(app, program, libraries)` when it runs apps. It reads `rt.App` and `rt.Program` and imports nothing generated. `runtime.conf` beside it ([keys](../emit/README.md)) names the app note with the executable's name, the roles it needs and fills, and a script for `bin/build` to run first. With `waits = <dir>` an app in which something waits gets that directory too, whose `index.ts` exports `const <name>: (waits: rt.Waits<W>) => rt.Library`. The first library given to `rt.start` runs the app.

Printed code never waits: no `async` outside `src/lib/`.

## Measured

One machine under other load, `bun` 1.5.0. A write is wall time over 20,000 writes, one run each.

| | One array per map | Runs of 128 |
|---|---|---|
| a write into a `Map[Int, record]` of 100 entries | 2.90 µs | 3.10 µs |
| 10,000 entries | 35.95 µs | 5.25 µs |
| 100,000 entries | 210.78 µs | 8.47 µs |

The platformer's checks take 13 s of CPU time (`user`, three runs on a busy machine: 12.2, 12.6 and 13.5 s). A third of it draws values, by `bun --cpu-prof`, and most of that goes through the world for one to draw again; what the constants hold is gone through once for a check.

One start of the to-do app, in CPU time (`user` and `system`, 20 starts, least of five rounds on the same machine):

| | ms |
|---|---|
| a program of one line, built as `bin/build` builds | 8.0 |
| the app built by `bin/build`, its modules loaded and nothing done | 8.0 |
| `--help` | 10.0 |
| `list` | 11.5 |
| `list`, built without bytecode | 19.0 |
| `list` from the source, `bun src/main.ts` | 34 |

## Open choices

| Question | Chosen |
|---|---|
| A loop that does not end | 20,000,000 `while` turns per check, then `E-RUNTIME`; no limit in an app |
| `if` over a literal, `1 < 2`, `x < x` | the branch taken; a call of the runtime's comparison: the linter refuses the plain form |
| A rule of the linter that judges the program and not how it is printed | off in the printed `biome.json`: a condition that is always so, an `else if` that asks the same again, a place set to itself, a text in small letters compared with a capital one, a number near π or one with many digits. What is wrong with a program `spec-lang test` says, and one that it takes passes its own `bin/check` |
| What TypeScript knows of a value | recorded generously: a cast too many, never a program that does not type-check |
| A name TypeScript or the output needs | a word of TypeScript gets `_` after it (`new_`); a name the output uses for itself (`w`, `rt`, `check`; `plan.rs` lists them) or one already in sight gets a number (`w2`) |

## Limits

- Judged on the corpus and the POCs, no proof.
- A `List` is an array. A `push` to a local that has its list for itself is the array's own; to any other place, as a `state`, it copies the list, so a loop that puts n items into a `state` takes n² steps: 100,000 of them 19 seconds of processor time, to a local 0.05 (one run each on a busy machine, 2026-12-25).
- The layout is Biome's for the forms of `sample.ts`; another form may come out otherwise, and then `biome check` is red. The projects of 300 random programs, `src/bin/hunt --only 0` to `299`, pass it and `tsc` (2026-12-25), and the hunt asks both of every program it prints.
- **The budget is not the engine's.** The engine counts every evaluation, up to 20,000,000 for each machine of a check. Here only the turns of `while` loops and the calls of functions that can come to themselves again count, up to the same number: what the engine finishes is never stopped, and what it stops may pass. The rest is bounded by its data alone.
- A recursion that does not end stops at JavaScript's own stack, not at the engine's depth. One that calls itself in the place of its result takes no room there: a check counts the calls and ends it, and a built app never ends, as with a `while` without end.
- Every `+`, `-` and `*` on `Int` is a call that checks its result, unless the optimiser says that it fits (`Prim.fits`) or both sides are words.
- The forms of `src/pending.rs` are refused by name. A check that would have to draw an `Id`, `Bytes` or another undrawn type of `src/drawn.rs` is refused at the declaration it would draw for.
- JavaScript has a zero with a sign. No operation of the language shows it, and none is taken off a value that leaves the program for a library's runtime.
- A constant or a claim that reads the world is `E-UNSUPPORTED`.
- The world is in memory and rules are synchronous; foreign bindings are one process-wide table.
- Linux with glibc for the `cli` store's lock; `tsc` and `biome` need the project's dependencies installed. TypeScript 7 has no `tsserver`, so an editor that takes its language server from the project's packages finds none there.
- The printed `biome.json` turns off `useMathMinMax`: it asks for `Math.max` of two `bigint`s, which throws. It is off for a `number` too.

# emit-ruby: the Ruby printer

> **State `As of 2026-12-22`.** A printer over the LIR ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)), `spec_lang_lir::Printer` for `@target(ruby)`. On every program of `src/bin/corpus` that lowers, its printed checks end as the engine's do and saw the same values, check by check. The two POC apps build with it: `pocs/todo-app/gen/ruby` (parity 68 of 68) and `pocs/platformer/gen/ruby` (parity 46 of 46, the four `shot` lines alike with `out/ruby`). It names no program and no library.

```bash
spec-lang build <project> --target ruby --tests --out <dir>   # then <dir>/bin/test: one JSON line per check
spec-lang build <project> --app <name> --out <dir>            # then <dir>/bin/build, bin/check, exe/<bin>
```

## What it writes

| File | From |
|---|---|
| `lib/<module path>.rb` | one per module: its types, constants, states, `fn`s, rules and laws in source order, each under `# rule add (todo/board.slg:21)` and its `@why` |
| `lib/program.rb` | the program as data (`PROGRAM`): every state, rule, `fn`, law, handler and pretend, and each app's manifest |
| `test/checks/<module path>.rb`, `test/checks.rb`, `bin/test` | every test, `@cases` row, property and law, under the names `spec-lang test` gives |
| `provenance.json` | which lines of the files above come from which declaration (crate `emit`) |
| `lib/spec.rb`, `lib/spec/` | the runtime, `prelude/` here; a file for a family of values (`time.rb`, `float.rb`: the table in `src/runtime.rs`) only where the program names something of it |
| `lib/kernel.rb` | the queue, the clock and the runs of a program in which something waits: states, `fn`s and rules like any other, made by `expand`. In a test `Spec::Testing::Scheduler` moves them, in an app `Spec::AppWorld`, by the system's clock |
| `lib/patterns.rb` | the table of each pattern over text, when the program has one |
| app only: `lib/libs/<library>/`, `test/libs/<library>/` | copied from `libs/<library>/real/ruby/` for each library the app uses |
| app only: `lib/app.rb`, `exe/<bin>`, `bin/build`, `bin/check`, `Gemfile` | the glue: `PROGRAM.apps`' manifest handed to the first library's `run`; `WAITS` says what falls due, `ANSWERS` what whoever asks from outside is told (`answers.rs`) |

A library's `real/ruby/runtime.conf` says what the printer needs of it: `entry` (the file to require), `module`, `executable = <note>.<param>` when it can run an app, `package = <name> <version>` per run-time gem, `serves = <handler>` where its `call` makes what tasks ask of the outside.

## Representation

Everything is evaluated in the LIR's order, whether its value is read or not. Where Ruby's own order differs (`xs.include?(x)` evaluates `xs` first) or a check stands before a value, a local holds what comes first, unless `lir::facts` says that the two commute.

| spec-lang | Ruby |
|---|---|
| `Int` | `Integer`, held to the engine's 128 bits: `Spec.int(a + b)` stops with `E-RUNTIME` where the result is computed, so before anything that comes after it. A command line or a store with a larger number holds no `Int` |
| `Text`, `Bool`, `()` | a UTF-8 `String`, `true`/`false`, `nil` |
| `List`, `Set`, `Map`, tuple | `Array`; `Spec::Set` and `Spec::Map`, a `::Set` and a `Hash` with their keys in ascending value order; `Spec::Tuple` |
| `Option[T]` | `Spec::Some` or `Spec::NONE`, never `nil` |
| a machine word, `Decimal`, `Time`, `Date`, `Id`, and any of them with a unit | the `Integer` the LIR stores; `Url` and `Token` a `String`. The value does not say what it is, so the printer hands its type to whatever shows it: `Spec.show(value, type)`. It does so only for such types |
| `+%`, low bits | `Spec::Words`; a word that comes from an `Int` any other way is checked: E-CLAIM |
| an unrounded number | `Rational`, reduced, both parts held to 128 bits by `Spec.exact` |
| `Float` | `Float`. `Spec.float` makes every NaN the one object `Float::NAN` and `-0.0` zero; the value order puts NaN last, and `Spec::Testing.same?` finds it equal to itself |
| `Bytes` | a frozen binary `String` |
| `Array[T, n]` | an `Array` of that size; an index outside it stops with E-CLAIM |
| `Atomic[T]` | its `T`: a program runs on one thread, so an order has nothing to say and is not printed |
| a range of what is not stored as an `Int` | `Spec::Interval`, by the value order; else a `Range` |
| `re"[a-z]+"` | a number into `Spec::Patterns`, which walks the compiler's own table: Ruby's `Regexp` is another language |
| record, sum | `Data.define` extended with `Spec::Record`; a module of variants (`Spec::Sum`): one frozen value, or a `Data` class when it has fields |
| `Page[Score]`, whose `Score` has a claim | `PageInt2 = Spec::View.of(PageInt, "Page") { [Spec::Type.list(Score)] }`: a type to check against and to draw from, with the values of `PageInt` |
| declared type | a `Spec::Type` value: `check` (E-CLAIM), and what generators and libraries read |
| `@memo(size: n)` | `Spec.memo(self, :fib, 3)` behind the method: what the last calls gave, by their arguments |
| `try_call(x)` | `Spec.outcome { x }`: `Spec::Ok` or `Spec::Err` |
| a `var` that has its list, set or map for itself ([`Grown`](../lir/README.md)) | `xs.push(x)`, `Spec::Lists.put(xs, i, v)`, `m[k] = v`, `s.insert(x)`, `Spec.change(rows, path, v)` change it. A set or a map of the runtime is frozen, so the `var` begins with a `dup` |
| any other write to a part (`shelf.rest[k].span.hi = v`) | a new root value from `Spec.put`; the part is checked, then each claimed value around it, innermost first |
| rule | a module method; in `Spec.rule do ... end` when a refusal could leave a write behind (`lir::facts`): the world and handler state are restored on any way out but a value |
| `@pre(n > 0)`, `@post(result > n)` | `Spec.pre("shop.pay", "n > 0" => -> { n > 0 })` where it is asked, between the guards of a rule; the body ends in `result = ..`, `Spec.post(..)` and `result`; each `old(e)` is a local before it. One that does not hold is a `Spec::Stop`. Of a call that a trace drew it is `Spec::Unowed`, and the call is not made |
| an operation of a handler | `Spec.effect("cli.out", :line, text)`: a library's runtime does it; in a test the pretend that `@given` names (`SUITE.with("shop.post/Kept") { [9] }`), else the handler's own. A pretend is data: what it is told, its state, and a lambda for each operation, which gives the reply and the state after it |
| a loop's turn, a call of a recursive `fn` or rule | `Spec.turn`: 20,000,000 of them end a check with `E-RUNTIME` |
| a call from outside every rule, in such a program | `Spec.call("shop.pay", 1)`: the machine makes a commit of it, and in a test does all that it causes. Inside a rule a call is a call |
| the body of a task | its method. `Spec.step(3) { .. }` is done once in a run, `Spec.look(4) { .. }` read once; `Spec.all`, `Spec.race` and `Spec.inline` are what they say. A pass runs the method from its beginning, and what the journal has is not done again; one that may go no further leaves it by `throw`. `Spec.await(5, "shop.pay") { .. }` is a call of a task with a run of its own, which ends when that run does; `Spec.run.attempt`, `.due` and `.key` are what the body asks of its run |
| a step for whoever called the task | a call of the rule that does it for them, `on_behalf: "shop.note"` in `lib/program.rb`: a trace shows that one |
| `t.eventually(p)`, `t.within(5s, p)` | `Spec.eventually(t, from: s) { .. }`, `Spec.within(5_000_000_000, t, from: s) { .. }`. The worlds of a trace know their time and their number (`Spec::Program#moment`); what comes after the last one is `Spec::Testing::FairEnd`; a law that is neither shown nor ruled out ends in `Spec::Open` |
| `@given` | items in order: `SUITE.set("shop.open") { true }`, `SUITE.put("shop.seats") { .. }` for a place inside a state, `SUITE.does { .. }` for a call, `SUITE.after("shop.sells")` for the end of a test, `SUITE.join("shop.pays") { \|ended\| .. }` for one behind another item. On a law too, whose traces all start from a copy of that machine |
| a device | its registers are a state, a record, and what was written to them is another. `Spec::Testing::Played` changes what can be read before each call that a trace draws |
| what comes next | `Spec::Testing::Scheduler`, a `Spec::Machine`: commits and lost races, the queue, what falls due, chance, lost calls (`scheduler.rb`), runs of tasks (`passes.rb`), the choices of a trace (`choices.rb`), a second run beside it (`pair.rb`), the faults that nobody lists (`faults.rb`), the values that somebody owns (`owned.rb`). Which state and rule is what is `p.schedule` in `lib/program.rb` |
| failure, stop, blocked | exceptions `Spec::Failure`, `Spec::Stop(code)`, `Spec::Blocked(code)` |

Which effects a rule has, what is recursive and which rules need an undo are read from `lir::facts`, never worked out here. Names come from the crate `emit`, so a name Ruby needs never meets a declared one.

`mod` is `Integer#%` (floored); `trim` uses the 25 code points; `lower` is `String#downcase` plus the final-sigma rule; sorting is the value order (`Spec.compare`), stable. Generation is the engine's SplitMix64 and bands (`lib/spec/testing/`), so a seed draws the engine's inputs, and a passing check prints the digest of the values it saw ([`scripts/corpus/README.md`](../../../scripts/corpus/README.md)).

## Measured

Method: `wc -l`; `time` of one `spec-lang build`, release build, one loaded machine, one run each.

| | Lines |
|---|---|
| this printer, `src/*.rs` | 4384 |
| its runtime, `prelude/` | 6027 |
| `libs/cli/real/ruby` (lib, tests) | 999, 181 |
| `libs/game/real/ruby` | 479, 93 |
| `libs/raylib/real/ruby` | 431, 85 |

`spec-lang build` of the platformer app: below 0.1 s. Median per run of the parity suites, generated against hand-written program, side by side in one suite run: 165 ms against 257 ms for the todo app, 138 ms against 120 ms for the platformer. Other work ran beside them, so only their order of size means something.

Judging 70 programs costs 154 CPU seconds in Ruby, 52 of them the platformer (`src/bin/corpus --target ruby --times`, one run at a load of about 170).

## Open choices

| Question | Chosen |
|---|---|
| Arguments | by position up to the first parameter with a default, by keyword from there |
| Names Ruby cannot take | a trailing underscore (`end_`, `hash_`), and a number when the program declares that too (`hash__2`); `self` in a claim is `this`; a top-level module named like a Ruby or runtime constant gets one too |
| A check a parameter already met | not repeated on a write of that parameter to a place of the same type; nor is what a removal leaves of a collection whose type has no claim of its own |
| The store's shape (`libs/cli`) | the [library's](../../../libs/cli/real/README.md#the-store), from the states' types and `stored` of the app |
| The store's environment variable, raylib's and the assets' | `<BIN>_STORE`, `<BIN>_RAYLIB`, `<BIN>_ASSETS`: the manifest's `variables` |

## Limits

- A write to a `state` copies the list, the map or the set it is in, so a loop that puts n items into one takes n² steps. Of a local that has its own it does not.
- A property or a law that draws a pattern where the program has none, data or a function is refused by name (`src/drawn.rs`).
- An app that stores a decimal, a `Float` or a machine word, or takes one from the command line, is refused by name.
- Agreement is of statuses and digests on the programs of the corpus; messages differ.
- No address is read or written: in the tests a device is played, and an app that comes to a `machine` body is refused.
- The budget counts turns of loops and calls that recurse, not every evaluation as the engine does, so the two stop at different points of a program that does not end. A recursion too deep for Ruby's own stack ends its check with a failure before the budget is spent.
- Lines are broken at lists, chains of `and`/`or` and blocks only; a long interpolated string stays long. No linter reads it: [what the gate asks](../emit/README.md#what-a-printed-gate-asks).
- The whole program and its type table load on every run of an app; no lazy loading, no fast store reader.
- `libs/raylib`'s asset loading (one model per variant of the sum `raylib#DrawModelEx` takes, the `lit` shader) is the platformer's shape, written generically; a second game will find what it assumes.
- Timings are one run on a busy machine; whether the generated app is slower than the hand-written one is not settled by them.

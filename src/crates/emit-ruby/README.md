# emit-ruby: the Ruby printer

> **State `As of 2026-12-21`.** A printer over the LIR ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)), `spec_lang_lir::Printer` for `@target(ruby)`. On the 56 programs of `src/bin/corpus`, 1383 checks, its printed checks end as the engine's do and saw the same values, check by check. The two POC apps build with it: `pocs/todo-app/gen/ruby` (parity 68 of 68) and `pocs/platformer/gen/ruby` (parity 46 of 46, the four `shot` lines alike with `out/ruby`). It names no program and no library.

```bash
spec-lang build <project> --target ruby --tests --out <dir>   # then <dir>/bin/test: one JSON line per check
spec-lang build <project> --app <name> --out <dir>            # then <dir>/bin/build, bin/check, exe/<bin>
```

## What it writes

| File | From |
|---|---|
| `lib/<module path>.rb` | one per module: its types, constants, states, `fn`s, rules and laws in source order, each under `# rule add (todo/board.slg:21)` and its `@why` |
| `lib/program.rb` | the program as data (`PROGRAM`): every state, rule, `fn`, law, handler with its pretend arms, and each app's manifest |
| `test/checks/<module path>.rb`, `test/checks.rb`, `bin/test` | every test, `@cases` row, property and law, under the names `spec-lang test` gives |
| `provenance.json` | which lines of the files above come from which declaration (crate `emit`) |
| `lib/spec.rb`, `lib/spec/` | the runtime, `prelude/` here, the same in every project |
| app only: `lib/libs/<library>/`, `test/libs/<library>/` | copied from `libs/<library>/real/ruby/` for each library the app uses |
| app only: `lib/app.rb`, `exe/<bin>`, `bin/build`, `bin/check`, `Gemfile` | the glue: `PROGRAM.apps`' manifest handed to the first library's `run` |

A library's `real/ruby/runtime.conf` says what the printer needs of it: `entry` (the file to require), `module`, `executable = <note>.<param>` when it can run an app, `package = <name> <version>` per run-time gem.

## Representation

Everything is evaluated in the LIR's order, whether its value is read or not. Where Ruby's own order differs (`xs.include?(x)` evaluates `xs` first) or a check stands before a value, a local holds what comes first, unless `lir::facts` says that the two commute.

| spec-lang | Ruby |
|---|---|
| `Int` | `Integer`, held to the engine's 128 bits: `Spec.int(a + b)` stops with `E-RUNTIME` where the result is computed, so before anything that comes after it. A command line or a store with a larger number holds no `Int` |
| `Text`, `Bool`, `()` | a UTF-8 `String`, `true`/`false`, `nil` |
| `List`, `Set`, `Map`, tuple | `Array`; `::Set` and `Hash` built in ascending value order; `Spec::Tuple` |
| `Option[T]` | `Spec::Some` or `Spec::NONE`, never `nil` |
| record, sum | `Data.define` extended with `Spec::Record`; a module of variants (`Spec::Sum`): one frozen value, or a `Data` class when it has fields |
| declared type | a `Spec::Type` value: `check` (E-CLAIM), and what generators and libraries read |
| a write to a part (`shelf.rest[k].span.hi = v`) | a new root value from `Spec.put`; the part is checked, then each claimed value around it, innermost first |
| rule | a module method; in `Spec.rule do ... end` when a refusal could leave a write behind (`lir::facts`): the world and handler state are restored on any way out but a value |
| a loop's turn, a call of a recursive `fn` or rule | `Spec.turn`: 20,000,000 of them end a check with `E-RUNTIME` |
| failure, stop, blocked | exceptions `Spec::Failure`, `Spec::Stop(code)`, `Spec::Blocked(code)` |

Which effects a rule has, what is recursive and which rules need an undo are read from `lir::facts`, never worked out here. Names come from the crate `emit`, so a name Ruby needs never meets a declared one.

`mod` is `Integer#%` (floored); `trim` uses the 25 code points; `lower` is `String#downcase` plus the final-sigma rule; sorting is the value order (`Spec.compare`), stable. Generation is the engine's SplitMix64 and bands (`lib/spec/testing/`), so a seed draws the engine's inputs, and a passing check prints the digest of the values it saw ([`scripts/corpus/README.md`](../../../scripts/corpus/README.md)).

## Measured

Method: `wc -l`; `time` of one `spec-lang build`, release build, one loaded machine, one run each.

| | Lines |
|---|---|
| this printer, `src/*.rs` | 2933 |
| its runtime, `prelude/` | 2175 |
| `libs/cli/real/ruby` (lib, tests) | 999, 181 |
| `libs/game/real/ruby` | 479, 93 |
| `libs/raylib/real/ruby` | 431, 79 |

`spec-lang build` of the platformer app: below 0.1 s. Median per run of the parity suites, generated against hand-written program, side by side in one suite run: 165 ms against 257 ms for the todo app, 138 ms against 120 ms for the platformer. Other work ran beside them, so only their order of size means something.

Judging 54 programs costs 117 CPU seconds in Ruby, 61 of them the platformer (`src/bin/corpus --force --times`).

## Open choices

| Question | Chosen |
|---|---|
| Arguments | by position up to the first parameter with a default, by keyword from there |
| Names Ruby cannot take | a trailing underscore (`end_`, `hash_`), and a number when the program declares that too (`hash__2`); `self` in a claim is `this`; a top-level module named like a Ruby or runtime constant gets one too |
| A check a parameter already met | not repeated on a write of that parameter to a place of the same type; nor is what a removal leaves of a collection whose type has no claim of its own |
| The store's shape (`libs/cli`) | from the states' types: scalars, then collections; a `Map` of records whose first field has the key's type is an array of the records |
| The store's environment variable, raylib's and the assets' | `<BIN>_STORE`, `<BIN>_RAYLIB`, `<BIN>_ASSETS`, from `@bin` |

## Limits

- Agreement is of statuses and digests on the programs of the corpus; messages differ.
- The budget counts turns of loops and calls that recurse, not every evaluation as the engine does, so the two stop at different points of a program that does not end. A recursion too deep for Ruby's own stack ends its check with a failure before the budget is spent.
- Lines are broken at lists, chains of `and`/`or` and blocks only; a long interpolated string stays long. No rubocop in the gate: `ruby -wc` on every file, the program's checks, the runtimes' minitest.
- The whole program and its type table load on every run of an app; no lazy loading, no fast store reader.
- `libs/raylib`'s asset loading (one model per variant of the sum `raylib#DrawModelEx` takes, the `lit` shader) is the platformer's shape, written generically; a second game will find what it assumes.
- Timings are one run on a busy machine; whether the generated app is slower than the hand-written one is not settled by them.

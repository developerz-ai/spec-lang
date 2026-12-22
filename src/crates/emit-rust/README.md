# emit-rust

> **Status `As of 2026-12-21`.** The Rust printer over the LIR ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)). `src/bin/corpus --target rust` shows `agrees on 48 of 48` programs; the todo app and the platformer build from it and pass their gates and parity suites.

`Rust` implements `spec_lang_lir::Printer` for `@target(rust)`. `tests(lir)` is a Cargo project whose `bin/test` runs every check; `batch(programs)` is one such project for many programs; `app(lir, name)` adds the manifest as Rust data and the runtimes of the app's libraries. It names no program and no library.

## Where things are

| File | Holds |
|---|---|
| `names.rs` | every Rust name a declaration, a local or a claim gets |
| `cx.rs` | Rust types, which fields are boxed, which checks are trivial, which declarations need the machine |
| `code.rs` | a printed expression and what must run before it; argument order |
| `expr.rs` `stmt.rs` `pat.rs` `prim.rs` | every node, statement, place and pattern; the 93 primitives |
| `decls.rs` | a module's file |
| `dty.rs` | `conform.rs` and `draw.rs`: a check and a generator per declared type |
| `seen.rs` | `seen.rs`: every value a world, a call or a constant holds, by the type it stands at: what a draw takes again |
| `machine.rs` `undo.rs` `checks.rs` | the world, handlers and traces; what a write leaves to undo; every check as data |
| `project.rs` `batch.rs` `app.rs` | the Cargo project of one program, of many, of an app with its manifest and library runtimes |
| `runtime/rt/` | the prelude, copied into each project; a file per type of values (`time.rs`, `exact.rs`) only into one that names it, a batch has them all |
| `tests/values.rs` | the runtime's values against every line of [`values.tsv`](../lir/vectors/values.tsv) |
| `tests/runtime.rs` | the prelude and the `cli` and `game` runtimes against a program written by hand |

What every printer needs is not here: names, library runtimes, the app's model, marks and `provenance.json` are the crate [`emit`](../emit/README.md); effects, commits, starts and divergence are `lir::facts` and `lir::walk`.

## Choices

| Of | Taken |
|---|---|
| `Int` | `i128`, every operation checked: outside it stops `E-RUNTIME`, as the engine does |
| Values | a struct per record, an enum per sum, `String`, `Vec`, `BTreeSet`, `BTreeMap`; a field that would contain its own type is a `Box`. Derived `Ord` is the value order |
| `Option` | `rt::Opt`, not Rust's: the language's order is `Some(x) < none` |
| Names | the program's own, in the case it wrote them. One the printer or its runtime uses gets a `_` at its end, a keyword is `r#x`; two that would meet get `_2` |
| The runtime | generic over `rt::program::Program`, which `machine.rs` implements for each program: a batch compiles `rt` once, and `tests/runtime.rs` runs it with no printer |
| The machine | `m: &mut Machine` first, only where a declaration needs it (a state, a rule, an effect, a function value) |
| A rule | what `facts` says it needs. One that never refuses after a write is a plain function; any other is `rt::undo::atomic`: each write pushes the old part on a log, and a halt puts the parts back, last first. A rule inside a rule shares the log |
| A check of a value | where a value is made or a part written, and where data comes from outside (a store, a foreign body). A record's or a sum's own claims are not asked again of a value that has its type, unless they read a state |
| A write to a part | the claims of every place around it are asked of the changed copy before it is stored |
| A program without end | a `while` turn costs one of 20,000,000 a check may spend; a call that can reach itself costs one of 30,000 levels. Out of either stops `E-RUNTIME`. Nothing else is counted |
| A recursive type | drawn as the engine draws it: past the fifth level only the variants of least height |
| A law | a trace is judged with eight sets of its other parameters; one that starts in a drawn world some set refutes, where the law is assumed, says nothing |
| A failure's data | kept as `show` prints it, so two values that show alike are equal there |
| A handler in an app | its pretend runs there too; the library's runtime reads the result (`out.text`) after the rule commits |
| A foreign body | in `tests` it blocks; in an app it calls `crate::libs::<library>::call(symbol, data)`, and its result is checked. The app's own checks run it: the platformer's `touch_matches_raylib` is `pass` there and `blocked` in `tests` |
| Layout | `prettyplease`, so a printer bug fails the build and not rustc; `cargo fmt --check` is not part of a printed gate |

`bin/test [<program>] [--shard i/n]` prints one JSON line a check, with the digest of [`scripts/corpus`](../../../scripts/corpus/README.md); shard `i` of `n` runs every `n`th check from the `i`th, each as it runs beside the others.

## A library's runtime

`libs/<name>/real/rust/` is copied to `src/libs/<name>/`; `mod.rs` is the module. `runtime.conf` is all the printer reads, and a key it does not know is refused:

| Key | Means |
|---|---|
| `executable = bin.name` | the note and parameter that name the binary; `main(&App)` of this library runs the app, or of the shape's library when the app has a shape |
| `provides = x`, `requires = x` | the one that provides it is also `crate::libs::x` |
| `build = link.rs` | a build script with a `link()` function, copied to `link/<library>.rs` |

A runtime reads `rt::app::App` (the manifest) and `rt::data` (values and types as data), so it never meets a program's Rust types.

## Measured

Method: one Linux x86-64 machine with other builds running on it (load average 31 to 36 on 8 cores), Rust 1.100, 2026-12-21. Times are user CPU seconds, not wall time.

| What | Result |
|---|---|
| Corpus | 48 of 48 programs, 1319 checks, agree with the engine. The engine and the LIR evaluator report no digest; 1261 checks have one here and in the Ruby printer's batch, and all are equal |
| `todo-app/gen/rust` | `bin/check` green; parity 68 of 68, 68 of 68 taking turns with `out/rust` over one store (`--mix`), `--race 40` with it loses none |
| `platformer/gen/rust` | `bin/check` green; parity 46 of 46; 4 of 4 machine-dependent lines, shot hashes among them, alike with `out/rust` |
| 1,000,000 ticks of `run` | 1.50 s printed, 0.14 s hand-written (`out/rust`). Median of 7 runs each, taken in turn; 1.47 to 1.52 and 0.14 to 0.15. The script is ten lines `100000 -`: a player who stands still, so no step is refused and nothing is undone |
| `spec-lang build` | todo 0.03 s, platformer 0.09 s |
| Lines, blank ones left out | printer 4740, prelude 1982; runtimes: cli 1002, game 512, raylib 612 |

## Limits

- **Slower than by hand.** The 1,000,000 ticks above cost about 11 times the hand projection. What is left is mostly `i128` arithmetic with a range check on every result, and records and lists passed by value. A whole list, set or map is copied when a claim around a written part must be asked, and by `insert` and `remove`.
- **The stack is reserved, not measured.** A check's thread reserves 512 MiB for its 30,000 levels, about 17 KB a call; a function whose frame is larger can overflow first, and that aborts the run.
- **The budget is per kind of work, not the engine's count.** A program near the engine's own limit can stop there and pass here, or the reverse.
- **Lint-clean is measured, not guaranteed.** The two apps pass clippy with warnings denied and nothing allowed. A program whose own names are not in Rust's case keeps them, and clippy says so; other corpus programs' projects print code it has remarks on.
- A state's initial value that needs the machine, and a state whose type's claim does, are `E-UNSUPPORTED`; no program of the corpus has one.
- An app's executable cannot be named `checks`: the project has that binary already.
- The `game` runtime checks the app's shape (the tick rule takes one record of `Bool` fields) when the app starts, not when it is built.
- `tests/runtime.rs` leaves out the `raylib` runtime, which links a C library: only the platformer's gate runs it.
- Provenance is per item, not per expression.
- `play` is checked by nobody but a person at the keyboard.
- Two programs judged the apps; another will find what the runtimes lack.

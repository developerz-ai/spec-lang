# emit-rust

> **Status `As of 2026-12-24`.** The Rust printer over the LIR ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)). `src/bin/corpus --target rust` agrees on every program of the corpus, 234; the todo app and the platformer build from it and pass their gates and parity suites.

`Rust` implements `spec_lang_lir::Printer` for `@target(rust)`. `tests(lir)` is a Cargo project whose `bin/test` runs every check; `batch(programs)` is one such project for many programs; `app(lir, name)` adds the manifest as Rust data and the runtimes of the app's libraries. It names no program and no library.

## Where things are

| File | Holds |
|---|---|
| `value.rs` | numbers and texts under a name, units, patterns: what they hold, and how what is computed is named again |
| `names.rs` | every Rust name a declaration, a local or a claim gets |
| `cx.rs` | Rust types, which fields are boxed, which checks are trivial, which declarations need the machine |
| `code.rs` | a printed expression and what must run before it; argument order |
| `moves.rs` | which reads of a local give its value away |
| `expr.rs` `stmt.rs` `pat.rs` `prim.rs` | every node, statement, place and pattern; the primitives |
| `logic.rs` | questions, and a value or another in its place |
| `picks.rs` | which lists that a filter makes nobody keeps |
| `decls.rs` `contract.rs` | a module's file; `@pre`, `@post` and `old(..)` around a body |
| `dty.rs` | `conform.rs` and `draw.rs`: a check and a generator per declared type |
| `seen.rs` | `seen.rs`: every value a world, a call or a constant holds, by the type it stands at: what a draw takes again |
| `machine.rs` `undo.rs` `checks.rs` | the world and traces; what a write leaves to undo; every check as data |
| `pretend.rs` | handlers as checks run them: which pretend answers, and what each operation does then |
| `drawn.rs` | the calls that a trace draws and nobody makes: whose `@pre` does not hold, and that hand on what nobody owns |
| `faults.rs` | the call that a trace with planned faults begins with, and which of its arguments a law is then asked of |
| `kernel.rs` | `waits.rs`: what the runtime asks of a program in which something waits, and what a call from outside every rule is. An app's `manifest::WAITS` and `rt/live.rs` hand it to the library that moves the world by the system's clock |
| `project.rs` `batch.rs` `app.rs` | the Cargo project of one program, of many, of an app with its manifest and library runtimes |
| `runtime/rt/` | the prelude, copied into each project; a file per type of values (`time.rs`, `exact.rs`) only into one that names it, a batch has them all |
| `tests/printed.rs` | programs made by hand (`lir/src/values.rs`), printed, built and run: the same lines, on parameters and on literals |
| `tests/world.rs` | the programs of [`lir/vectors/world`](../lir/README.md), printed, built and run: every digest is the model's |
| `tests/values.rs` | the runtime's values against every line of [`values.tsv`](../lir/vectors/values.tsv) |
| `tests/runtime.rs` | the prelude and the `cli` and `game` runtimes against a program written by hand |

What every printer needs is not here: names, library runtimes, the app's model, marks and `provenance.json` are the crate [`emit`](../emit/README.md); effects, commits, starts and divergence are `lir::facts` and `lir::walk`.

## Choices

| Of | Taken |
|---|---|
| `Int` | `i128`, every operation checked: outside it stops `E-RUNTIME`, as the engine does |
| `Array[T, n]` | `[T; n]`, its items in the value itself, and a `list.*` reads it as a slice. One of more than 64KiB is refused, for a local of it lies on the stack |
| `Atomic[T]` | `rt::atomic::Atomic<T>` over `std::sync::atomic`: `r.tail.store(x, Ordering::Release)`. In a state the machine's method makes the step and logs what was there. The orders are printed as they are written and shown by no check: every check runs on one thread, and a rule has `&mut Machine`. A rule that is lent a place works on the value moved in and out, so the printed code is no ring between an interrupt and a program as it stands |
| Values | a struct per record, an enum per sum, `String`, `Vec`, `BTreeSet`, `BTreeMap`; a field that would contain its own type is a `Box`. Derived `Ord` is the value order |
| An `Int` in a record | an `i64` where the declared type of the field lets no wider number in: `no: 0..=99`. It is read as `Int::from(row.no)`, so what is worked out of it is as wide as ever; two of them are compared as they are |
| A list that nobody keeps | is not made, or holds references: `xs.map(f).min()` is one pass, `rt::list::least_of(&xs, f)`; what `filter` picks out of a local, and is only looked at, is a `Vec<&Row>`, `rt::list::those(..)`. A loop over a state's list that its body leaves alone copies each item in its turn, not the list |
| A number or a text under a name | a type of its own around what it holds: `Time(pub Int)`, `Decimal<2>`, `Url(pub String)`; a machine word is Rust's, `u8` to `i64`. A unit is a struct printed into `units.rs`: `Usd`, `FloatMPerS2`. Text and order go by the type; arithmetic is on what is inside: `Time(rt::int::add(a.0, b.0)?)` |
| A machine word | `+%` is `a.wrapping_add(b)`, low bits are `n as u8`. What comes from an `Int` by any other way is checked: `rt::word::fit::<u8>(n)?` stops `E-CLAIM` |
| `Float` | `rt::float::Float`, an `f64` with one NaN, the greatest, and one zero, so that `==` and the order are the language's. Its operators are Rust's |
| An unrounded number | `rt::exact::Exact`, a reduced fraction of two `i128`. A product past 128 bits on the way is computed in 256 |
| A pattern over text | its tables, in `patterns.rs`: `re"a+"` is a `&'static` one of them, and a text is read once |
| A literal that is shown | says its type when nothing around it does, `(2_i128, true).show()`, `(9_i128 + 3_i128).show()`: Rust takes a bare one for an `i32` |
| `Option` | `rt::Opt`, not Rust's: the language's order is `Some(x) < none` |
| A refusal | `rt::fail("Full", vec![n.show()])`. Where some pattern reads what a `Full` carries, `rt::fail_with("Full", vec![rt::datum(n)])` keeps the values too, and the pattern is `Some(n) = f.datum::<Int>(0)` |
| Names | the program's own, in the case it wrote them. One the printer or its runtime uses gets a `_` at its end, a keyword is `r#x`; two that would meet get `_2` |
| The runtime | generic over `rt::program::Program`, which `machine.rs` implements for each program: a batch compiles `rt` once, and `tests/runtime.rs` runs it with no printer |
| A parameter | lent, `&str`, `&[T]`, `&Row`, unless it is `Copy`, has a default, or the body gives the name another value. So is an item that a loop, `all` or `map` is at, and what a claim is about. Who keeps a value copies it: `x.to_owned()` of what is lent, `x.clone()` of one's own |
| A question | as clippy would have it: `(1..=5).contains(&n)`, `a >= b` for `not (a < b)`, `Ok(c)` for `if c { return true; } return false;` |
| `x else y` | `m.get(k).copied().unwrap_or(y)` where only the key can be missing, else `rt::handled(..)?`, which lets a stop through |
| What an arm binds | lent, by its name in the pattern: `Num { of: n, .. } => *n` |
| A read that is the last | takes the value, `Pair { a: row.clone(), b: row }`: what `lir::facts::LastReads` says, but where Rust still holds a reference into the local (`moves.rs`). One mistaken for the last would not compile |
| A constant | a literal is a `const`; any other is a function, `move_table()?`, that lends the one value it works out the first time |
| `@memo(size: n)` | `rt::memo::kept`, per thread: the last `n` arguments with what they gave |
| `fits` | `a + b` where `lir::facts` says the result is an `Int`; else `rt::int::add(a, b)?` |
| What clippy is asked | of the runtimes everything. Of the program what the printer can get wrong: `src/lints.rs` prints what is off into `src/lib.rs`, each with its reason. That something is always so, said twice or read by nobody is the author's, whom `spec-lang` tells |
| The machine | `m: &mut Machine` first, only where a declaration needs it (a state, a rule, an effect, a function value) |
| A rule | what `facts` says it needs. One that never refuses after a write is a plain function; any other is `rt::undo::atomic`: each write pushes the old part on a log, and a halt puts the parts back, last first. A rule inside a rule shares the log |
| `@pre`, `@post` | a line each around the body, `rt::contract::pre(n >= 0, "..")?`, which stops with `E-CLAIM-PRE` or `E-CLAIM-POST`; an `old(..)` is a local before the body. Where a trace draws calls of a rule, its `@pre` asks whether this is the drawn call: that one is then not made (`Program::drawn`), and one that a body makes stops |
| A check of a value | where a value is made or a part written, and where data comes from outside (a store, a foreign body). A record's or a sum's own claims are not asked again of a value that has its type, unless they read a state |
| A write to a part | the claims of every place around it are asked of the changed copy before it is stored |
| A program without end | a `while` turn costs one of 20,000,000 a check may spend; a call that can reach itself costs one of 30,000 levels. Out of either stops `E-RUNTIME`. Nothing else is counted |
| A draw | `rt/draw.rs` has whole numbers, texts and sizes; `draw_time.rs`, `draw_date.rs`, `draw_url.rs`, `draw_text.rs` (of a type that claims a pattern), `draw_amount.rs` and `draw_float.rs` the others, each only in a program that draws one. `Typed`, printed, is what was seen: the values of each type, and the numbers of each kind, for a length of time leans on no `Int` |
| A recursive type | drawn as the engine draws it: past the fifth level only the variants of least height |
| A law | a trace is judged with eight sets of its other parameters; one that starts in a drawn world some set refutes, where the law is assumed, says nothing. The world of a `@given` is built once, as a test's is, and each trace starts from a copy of that machine |
| `own T` | a ledger, the list of the values that somebody owns, is a state of the `World` that no digest and no draw has. A trace hands on one of its values (`rt/owned.rs`), and calls no rule that wants more of them than there are (`Program::may_call`) |
| A device, `@mmio` | in a test project a record of the `World` for its registers and the list of what was written in `Machine.kernel`, as [the LIR has it](../lir/README.md#devices): ordinary reads and writes, no `read_volatile`. Before a call that a trace draws the device changes some of what can be read (`Program::registers`). An app with one is refused |
| `t.eventually`, `t.within` | after the last step a copy of the machine goes on by itself (`rt/ahead.rs`), and what it shows is the trace's tail: the claim holds, is false, or is open, which is `F-BLOCKED`. Only a law that asks has one |
| A fault that no test lists | `LawDecl::planned` is `Some` for a law whose traces lead to a call of the outside: `rt/faults.rs` follows a few calls to their end, and each again with one thing going wrong, behind the drawn traces |
| A failure's data | kept as `show` prints it, so two values that show alike are equal there |
| A handler in a check | a struct with what its pretend is told and what it keeps. Where a test may name another, `Handlers` has an enum of those that may answer, and an operation asks which it is; with none that answers unasked it is an `Option`, and `None` stops `E-NAME-AMBIG`. `@given(Late(by: 3))` is `Given::Answer`: every pretend begins before the rest of the world is set, a parent's first |
| A handler in an app | its pretend runs there too; the library's runtime reads the result (`out.text`) after the rule commits |
| A foreign body | in `tests` it blocks; in an app it calls `crate::libs::<library>::call(symbol, data)`, and its result is checked. The app's own checks run it: the platformer's `touch_matches_raylib` is `pass` there and `blocked` in `tests` |
| What waits | a program with a `kernel` (an event, a task, a timer, a deadline, a clock) has it as states, functions and rules like its own, in a module `kernel`; those states are `Machine.kernel`, apart from the `World` that a law sees. `rt/world.rs` holds what no function says: what is one commit, and what comes next. `waits.rs` tells it which function has which part |
| A task | a pass goes through the body from its beginning: `rt::task::step(m, site, \|m\| ..)?` gives what the journal has, or makes the step and keeps it. A pass that must wait ends by a halt that no `else` handles. `all`, `race` and `look` are such steps |
| A task that a task calls | without a key, tries or a budget it is a part of the run around it. With one it has a run of its own: `rt::task::call_run::<_, waits::Charge>(m, 3, \|m\| Ok((n, until)))?` starts it or joins the one with its key, and the pass waits until `ended` says how it ended. `run.attempt`, `run.due` and `run.key` are `rt::task::facts(m)?` |
| A step for whoever called | calls a rule made for it, `Event::AddFor { by, n }`. A trace has it as the rule it stands for: `Waits::stands_for` gives `Event::Add { n }` |
| A law over two traces | the first is drawn as a list of `Choice { next, order }`, a call, a turn of what is ready, what falls due, a crash; the second takes the same choices with a few left out, changed or added (`rt/pair.rs`). What is not there to happen in the second run is no step |
| A run of a check | from one seed: `Between` holds the order stream, the faults a test asked for, and what a trace has seen. A trace of a program in which something waits draws each step among calls, passing time, faults and crashes (`rt/choice.rs`) |
| A default of a call from outside | evaluated in the commit of the call, `rt::task::call_with(m, \|m\| ..)`: what it reads is what the rule sees |
| Layout | `prettyplease`, so a printer bug fails the build and not rustc; `cargo fmt --check` is not part of a printed gate |

`bin/test [<program>] [--shard i/n]` prints one JSON line a check, with the digest of [`scripts/corpus`](../../../scripts/corpus/README.md); shard `i` of `n` runs every `n`th check from the `i`th, each as it runs beside the others.

## A library's runtime

`libs/<name>/real/rust/` is copied to `src/libs/<name>/`; `mod.rs` is the module. `runtime.conf` is all the printer reads, and a key it does not know is refused:

| Key | Means |
|---|---|
| `executable = bin.name` | the note and parameter that name the binary; `main(&App)` of this library runs the app, or of the shape's library when the app has a shape |
| `provides = x`, `requires = x` | the one that provides it is also `crate::libs::x` |
| `serves = x` | `call` of the module makes what the handler `x` is asked in an app ([how](../../../libs/cli/real/README.md#a-library-that-calls-the-outside)) |
| `calls = dir` | the module that makes these calls is `<dir>/mod.rs`, `crate::libs::<name>_calls`, and only an app that calls somebody has it. The dependencies of a `Cargo.toml` there become the app's; the `Cargo.lock` beside it, under the app's name, its lock; and `config.toml` its `.cargo/config.toml` |
| `build = link.rs` | a build script with a `link()` function, copied to `link/<library>.rs` |

A runtime reads `rt::app::App` (the manifest) and `rt::data` (values and types as data), so it never meets a program's Rust types.

## Measured

Method: one Linux x86-64 machine with other builds running on it (load average 31 to 36 on 8 cores), Rust 1.100, 2026-12-21. Times are user CPU seconds, not wall time.

| What | Result |
|---|---|
| Corpus | 234 of 234 programs, POCs and libraries' suites among them, agree with the engine in the status and the digest of every check (2026-12-24, on GitHub's machines) |
| Values | 2,961 of 2,961 lines of `values.tsv` (2026-12-23) hold in the runtime, and as printed programs, each on parameters and on literals |
| The world | the 247 checks of `lir/vectors/world` end with the model's digest, from seed 0, one trace a law; `clippy --all-targets -D warnings` finds nothing in the programs printed |
| `todo-app/gen/rust` | `bin/check` green; parity 68 of 68, 68 of 68 taking turns with `out/rust` over one store (`--mix`), `--race 40` with it loses none |
| `platformer/gen/rust` | `bin/check` green; parity 46 of 46; 4 of 4 machine-dependent lines, shot hashes among them, alike with `out/rust` |
| A tick of `run` | 2,286 instructions printed, 815 in the hand-written `out/rust` (2026-12-24): callgrind over 3,000 and over 6,000 ticks of a player who stands still, the difference divided by 3,000, so no step is refused and nothing is undone. The same program printed with every list that a filter or a loop makes copied, and the numbers of its records in 128 bits, takes 3,698; with the lists lent 2,825 |
| 1,000,000 ticks of `run` | 0.29 to 0.38 s printed, 0.14 s hand-written, 5 runs each on 2026-12-24 at a load average of 23. The script is ten lines `100000 -`, of the same player |
| An app's release build | one unit and `lto = "fat"`: 16.9 s of processor time from nothing where Cargo's own settings take 17.5, a binary of 716 KB where it was 957, and the ticks above in 0.97 s where they took 1.20 (platformer, before its arguments were lent) |
| `spec-lang build` | todo 0.03 s, platformer 0.09 s |
| Lines, blank ones left out | printer 9954, prelude 6405; runtimes: cli 1814, game 512, raylib 612 |

## Limits

- **Slower than by hand.** A tick costs 2.8 times the instructions of the hand projection. Of its 2,286 a sixth is the allocator, for the crawlers that are copied before a loop changes them and for the lists that `map` makes, and a seventh asks whether a number lies in the range of its type, which the hand projection does not ask. A whole list, set or map is copied when a claim around a written part must be asked, and by `insert` and `remove`.
- **The stack is reserved, not measured.** A check's thread reserves 512 MiB for its 30,000 levels, about 17 KB a call; a function whose frame is larger can overflow first, and that aborts the run.
- **The budget is per kind of work, not the engine's count.** A program near the engine's own limit can stop there and pass here, or the reverse.
- **Lint-clean is measured, not guaranteed.** `bin/check` asks clippy, and not `cargo fmt` ([what a printed gate asks](../emit/README.md#what-a-printed-gate-asks)). The judge asks it of every program of the corpus and the hunt, as printed; `tests/printer.rs` asks it of a dozen programs with next to nothing off. What clippy's `style` and `complexity` would say of the others is not looked at.
- A state's initial value that needs the machine, and a state whose type's claim does, are `E-UNSUPPORTED`; no program of the corpus has one. A call of a function that takes a function needs it, `lends(3, f: x => x + 1)`, for what it is handed may read a state; the core's own `map` and `fold` do not.
- An app's executable cannot be named `checks`: the project has that binary already. Nor `build`, `deps`, `examples`, `incremental`, `checks.d` and what begins with `libprogram.`, which Cargo has or writes beside it. One with a `.` in its name is built with a `-` there, for Cargo takes no other, and `bin/build` gives the file its name.
- The `game` runtime checks the app's shape (the tick rule takes one record of `Bool` fields) when the app starts, not when it is built.
- `tests/runtime.rs` leaves out the `raylib` runtime, which links a C library: only the platformer's gate runs it.
- Provenance is per item, not per expression.
- No generator draws `Data` or a function, nor a pattern where the program writes none: a property or a law with one is refused by name.
- `play` is checked by nobody but a person at the keyboard.
- Two programs judged the apps; another will find what the runtimes lack.

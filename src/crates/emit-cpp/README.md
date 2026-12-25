# emit-cpp

> **Status `As of 2026-12-22`.** The C++23 printer of [decision 009](../../../docs/decisions/009-one-compiler-any-language.md): `spec_lang_lir::Printer` for target `cpp`. On every program of `src/bin/corpus` its printed checks end as `spec-lang test` ends them, having seen the same values; the two POCs' `gen/cpp` pass their gates and parity suites. It names no program and no library.

## What it prints

```text
Lir ──decls.rs────> include/<module>.hpp + src/<module>.cpp   types, constants, fns, rules; each under `// rule a.b (file.slg:line)`
    ──machine.rs──> program/machine    World (every state), one class per handler and its pretend, Machine
                    program/waits      what the runtime asks of a program in which something waits
                    program/foreign    one function per `foreign` symbol: blocked for tests, bound to lib::<library> for an app
    ──checks.rs───> tests/checks.cpp   every check and its generators; given.rs: where it starts; laws.rs: what a trace is made of; seen.rs: what a draw takes again
    ──app.rs──────> program/data       every record and sum as rt::Data and back
                    program/manifest   the app as rt::meta::App: notes, rules, parameters, triggers, states, laws of one world, and for a
                                       library with `paths` what whoever asks from outside is told (rt::meta::Answers)
                    lib/<library>/     libs/<library>/real/cpp/, as its runtime.conf says
    + runtime/ (verbatim), CMakeLists.txt, bin/, .clang-format, provenance.json
```

| Method | Gives |
|---|---|
| `tests` | one program's checks as a project of its own, formatted |
| `app` | an app with its libraries' runtimes, its manifest and its checks, formatted |
| `batch` | many programs' checks as one project for the judge: `rt` is one static library and one precompiled header for all, and a program is one unit (`UNITY_BUILD`); not formatted, only a compiler reads it |

| File | Does |
|---|---|
| `src/emit/` | expressions, statements, patterns, `conform`, the primitives; `Fx` is one body being printed. `value.rs` has the numbers and texts under a name of their own |
| `src/family.rs` | which parts of the runtime a file includes and a project carries |
| `src/pending.rs` | the forms that are refused by name |
| `src/drawn.rs` | what the checks draw: the types that are refused by name, and which kinds of number, of which each has a pool of known ones |
| `src/contracts.rs` | `@pre`, `@post` and `old(..)` of a function or a rule |
| `src/waits.rs` | `program/waits.cpp`: which state, function or rule of the kernel has which part; what a call from outside every rule is, by a test or by a task |
| `src/names.rs` | every C++ name once, before anything is printed: two declared names never meet, whatever C++ or the runtime keeps for itself |
| `src/decls.rs` | a module's declarations and their definitions; a type that holds itself keeps that field in `rt::Box` |
| `src/headers.rs` | what stands in which header, in an order C++ accepts. Modules whose headers would include each other have one for all of them: `boxes.Box[Thing]` holds what `shop` declares, and `shop` a function that gives one |
| `src/project.rs` | the runtime's files, CMake, scripts, `clang-format`: one process per 64 KiB of C++, at most one per core, and none for a unit whose layout an earlier build kept (`Printer::keeping`). It runs until a pass changes nothing: of 300 random programs 21 had a line that only a second one joins |
| `runtime/include/rt` | `Int`, `Text` by code point, `Option`, ordered `Set` and `Map` (`std::set`, `std::map` over `<=>`), `show`, failures, traces, `Atomic`, the budget |
| `runtime/tests/rt` | the test runner, the digest, and the engine's draws that need no type of the program (`draw`; `draw_time`, `draw_date`, `draw_url`, `draw_pattern`, `draw_amount` and `draw_float` for the programs whose checks draw such values; `choice` for the traces of one in which something waits, `ahead` for what comes after them, `planned` for the faults nobody lists, `pair` for laws over two of them, `owned` for what they hand on) |
| `runtime/test` | the runtime's own test, printed nowhere |

What an expression can do (fail, stop, read or write a state) comes from `lir::facts`; names, provenance, the manifest's model and the libraries' runtimes come from [`emit`](../emit/README.md).

## How it keeps the LIR's meaning

| Meaning | In C++ |
|---|---|
| `Int` | a checked 128-bit integer (`__int128`, `__builtin_*_overflow`): a result outside -2^127 .. 2^127 - 1 stops `E-RUNTIME`, as the engine's `i128` does |
| `Time`, `Decimal[s]`, `Id`, `Date`, `Url`, `Token` | a struct around the `Int` or the `Text` it is stored as: `rt::Time`, `rt::Decimal<2>`. No larger, and no other type is taken for it |
| a unit | a part of the type: `rt::Quantity<rt::Decimal<2>, "USD">` |
| `u8` .. `i64` | `std::uint8_t` .. `std::int64_t`. `+` goes through `Int` and back through `rt::to_word`, which stops `E-CLAIM`; `+%`, `-%`, `*%`, and `&`, `\|`, `^` of unsigned words, stay on the machine's own |
| `Array[T, n]` | `rt::Array<T, n>`, which is `std::array`: its items lie in the value itself. A `list.*` reads a copy of them as a `rt::List`. One of more than 64KiB is refused, for a local of it lies on the stack |
| `Atomic[T]` | `rt::Shared<T>` over `std::atomic<T>`: `r.tail.store(x, std::memory_order_release)`. In a state the machine makes the step and keeps what was there. The orders are printed as they are written and shown by no check: every check runs on one thread. A rule that is lent a place works on a copy of it, so the printed code is no ring between an interrupt and a program as it stands |
| `Float` | a `double` with one NaN and one zero, ordered by `std::strong_order`; its digits are `std::to_chars`'s. A project with one is compiled with `-ffp-contract=off`, so no product and sum are fused |
| a decimal nobody has rounded | `rt::Exact`, a reduced fraction; what stands between two of them has 256 bits |
| `@pre`, `@post` | `rt::owes(from != to, "shop.pay: from != to")` between the access and the edges of a rule and its guards, `rt::promises(..)` of the local `result` behind the body; one that fails is false. `old(e)` is a copy named before the body. Both stop, which no `else` handles; a call that a trace draws and that its own `@pre` rules out is not made (`rt::Drawn`) |
| a language failure, a stop | the exceptions `rt::Failure` and `rt::Stop`; only the first is ever handled |
| left to right | arguments that could be told apart by their order are named first, each on its own line |
| a rule is atomic | `const auto rule = ctx.atomic();`, an RAII guard over an undo log: each write first keeps what puts the old value back, and a guard left by an exception runs those entries, newest first. Past 64 entries a rule keeps the states it still writes whole. A rule that cannot fail after a write has no guard |
| a program that does not end | a `while` turn and a call of a function that can reach itself count: 20,000,000 of them in one check, or 30,000 such calls nested, stop `E-RUNTIME`. Checks, and an app when its program recurses, run on a thread with a 512 MB stack |
| a claim | `valid(value)` beside its type; a record or sum is checked where it is made, an argument, a result and a write where the LIR says |
| a condition of a call | access, the edge of a flow, the guards, in this order, each on its own line before the body; one that fails while it is evaluated says no; what an error carries is computed for a no alone |
| `try_call(x)` | `rt::Outcome<T>`, a value or a failure; a stop goes on up |
| `@memo(size: n)` | `static thread_local rt::Memo<Result, Args...>`: the last n results computed, by their arguments; a failure is not kept |
| what waits | a program with a `kernel` (an event, a task, a timer, a deadline, a clock) has it as states, functions and rules like its own, in a namespace `kernel`; those states are `Machine::kernel`, apart from the `World` that a law sees. `Machine` is an `rt::Waiting`, or an `rt::Tasks` where there is a task: those say what is one commit and what comes next, and ask the program through virtual members |
| a task | a pass goes through the body from its beginning: `rt::step<3>(ctx, program::rule::shop_pays, n)` gives what the journal has, or makes the step and keeps it. A pass that must wait ends by the exception `rt::PassEnd`, which no `else` handles. `rt::all`, `rt::race` and `rt::look` are such steps. An argument that can end without a value is inside the step |
| a step done for who called the task | the rule that `expand` made for it is called by its number like any other; `Machine::on_behalf` says which rule it stands for, and a trace has the call of that one, without the caller |
| `run.attempt`, `run.due`, `run.key` | `ctx.facts<kernel::Facts>().attempt`: of the run whose pass this is |
| a task that a task calls and that has a run of its own | `rt::await<2>(ctx, program::rule::shop_pay, start)`: starts that run, or gives what its journal has of it. For as long as the run lives the pass ends by an `rt::PassEnd` that is `held` and says for which runs; a block waits for those of all its branches when none of them can go on. A call by a test of a run that has to wait lets everything else happen until it has ended |
| a call from outside | by a test `ctx.call(..)`, a commit and then all that it causes; by a task `ctx.asked<T>(..)`, a step of a trace. A default is evaluated in the commit, so it reads what the rule sees |
| a call that can be lost | `ctx.send("Unreachable", ..)`: the request or the reply may be lost, or it comes twice |
| a run of a check | from one seed: `rt::Between` has the order in which things overtake each other, the faults a test asked for, and what a trace has seen. A trace of a program in which something waits draws each step among calls, passing time, faults and crashes |
| a lambda | `[&]` where a helper of the runtime calls it and forgets it: `prims::lent` lists those. Handed to anything else it is kept: a `std::function` of the type that the LIR has, with copies of its locals, `[=]`, and of the members of a handler that it reads, `[=, by_ = by_]` |
| a pattern | what it asks, joined by `&&`, then the names it binds: a name written twice compares the two parts. An error is asked by its name, and its data is read at the types of the record of that name. A `match` on an `enum class` is a `switch` |
| a default | a C++ default when it reads no other parameter; otherwise it is written at the call, after the arguments given. One that leaves itself out in a call, or that its header would need itself for, is a function: `steps_below(n)` |
| `@given(a, b)` | `suite.starts_from(ctx, ..)` for the first test, `suite.joins(..)` for one behind another item: what it changed is put over the world that stands by a rule of the kernel, whose refusal is `E-WORLD`. Of a law it is the `.given` of its `LawDef`: it is built again for each trace, from the ends of tests that are kept |
| `t.eventually(p)`, `t.within(d, p)` | `rt::comes(t, s.after.moment, d, p)`: each world has an `rt::Moment`, when it was and which one it is, that `==` and `show` pass over. Behind its last step `AheadSuite` watches what still happens and keeps it as `t.tail`; what neither shows is thrown as `rt::Open`, which only the judge of the law catches |
| planned faults | `PlannedSuite`: after the drawn traces of a law, those of an `rt::Plan`, which says for each call to the outside how it ends |
| a law over two traces | `PairSuite`: what happens in a trace is an `rt::test::Choice`, which `next` draws and `does` makes; the second run makes those of the first by their number among what is possible there, but for the few that are left out, changed or added |
| `Page[Score]`, a view of `Page[Int]` | another name, `using Page_Score_ = Page_Int_;`, with a function of its own that asks its claims, `valid_page_score`, and a draw of its own |
| a device, `@mmio` | its registers are a record in `World`, what was written is a list in `Machine::kernel`, and neither is in a digest. `suite.registers` draws what a device changes before a call that a trace draws. Nothing reaches an address: these are the checks |
| an owned value | its type's ledger is a state of `World`, `live_slot`, in no digest. `.draw` of a rule takes such an argument from there, and `.callable` says whether there are enough |
| a header | read once by a macro of its own, `SLG_todo_board_HPP`, and never by `#pragma once`: after a change of a comment ccache can answer with the old precompiled header, and GCC, which knows a once-only file by its bytes, then reads it twice |
| a pretend that reads the clock | its operation has the machine as its first parameter, in every class of that handler |

## Run it

```bash
target/release/spec-lang build ../pocs/todo-app/src --target cpp --tests --out <dir> && <dir>/bin/test
target/release/spec-lang build ../pocs/platformer/src --app SkyhopCpp --out <dir> && <dir>/bin/check
bin/corpus --target cpp                # the judge
../bin/test emit-cpp                   # needs clang-format, cmake and c++
```

[What `bin/check` asks](../emit/README.md#what-a-printed-gate-asks), beside that of the other languages. One build at a time runs in a folder, and a second waits for its end: `bin/build.cmake`, which every script of a project calls, holds a lock of the system on `build.lock` for as long as it runs. It says a word only when it has to wait, and none behind the reason why a build failed. Two at once would overwrite the precompiled header that the other's compilers are reading. `CMAKE_BUILD_PARALLEL_LEVEL` says how many compilers run; without it, as many as there are cores.

`tests/values.rs` prints a program of every line of `lir/vectors/values.tsv`, on parameters and on literals, and of the programs of `lir::values`, and runs it. `tests/agree.rs` runs programs of the corpus against the LIR's evaluator; `tests/world.rs` prints the programs of [`lir/vectors/world`](../lir/README.md): every digest is the model's, and past the first trace the evaluator's; `tests/runtime.rs` builds `runtime/test` with every warning an error and runs it under the address and undefined behaviour sanitizers; `tests/compilers.rs` gives a printed app to Clang; `tests/build.rs` starts two builds at once, ends one in the middle, and counts how many steps run beside each other. What `values`, `agree` and `world` print is built in one project, so its runtime is compiled once.

## Measured

Method: user CPU seconds of `/usr/bin/time`, this printer against the one before it (a process of `clang-format` per file, a project per program, a copy of the world per rule call), run in turn on one machine with 16 threads. Caveat: other builds were running, so wall times are left out and CPU times are high; compare the columns, not the numbers with those of another day.

| What | Before | This printer |
|---|---|---|
| `SkyhopCpp` printed, median of three | 6.3 s | 1.6 s |
| Five programs (`f01`, `f24`, `f30`, `p02`, `p05`) printed, built and run, no compiler cache, one run | 71 s | 34 s |
| 1,000,000 idle ticks of `SkyhopCpp`: `run` on ten `100000 -` lines, median of seven | 2.15 s | 1.72 s |
| 10,000 calls of a rule that writes one entry of a map of 10,000 | 4.9 s | under 0.01 s |

The pass that finds nothing to change doubles a first print: `SkyhopCpp` 2.4 s and 4.4 s, the checks of `pocs/sheet` 3.8 s and 6.8 s. Method: as above, one run each with nothing kept from before, the toolchain in its development profile (2026-12-25). A later print costs 0.2 s and 0.4 s with one pass as with two.

Building an app, `SkyhopCpp` with its libraries, checks and tests: everything but the program's own modules is compiled with `-O1`, and shares one precompiled header (`CMAKE_ONCE` in `src/app.rs`). Method: `cmake --build --parallel 8` into an empty folder, GCC 16, no compiler cache, user CPU seconds, both ways in turn, two runs each; the caveat above holds.

| What | All with `-O3` | Split |
|---|---|---|
| the whole build | 133 s, 136 s | 87 s, 85 s |
| the app's `build/checks`, median of three | 2.14 s | 2.46 s |
| the 1,000,000 idle ticks, median of seven | 1.31 s | 1.36 s |

The judge's batch, one unit for each program instead of one for each of its files. Method: `bin/corpus --target cpp --times --shard 2/8`, 22 programs, processor seconds, one run each on GitHub's machines. The two machines count as equally fast, for they ran the same checks in 6.4 s and 6.3 s; the third may not be.

| What | Units by file, `-O1` | Units by program, `-O1` | Units by program, `-O0` |
|---|---|---|---|
| building | 102.0 s | 76.8 s | 78.0 s |
| running | 6.4 s | 6.3 s | 37.8 s |

The ticks gain little from the undo log: the platformer's world is one small level, so copying it was a few percent of the instructions (`valgrind --tool=callgrind`, 5,000 ticks), and nearly all of the gain is `rt::claim`, whose passing side is inline. The last row is what the log is for: a rule costs what it writes, not what the world holds.

| What | Lines (`wc -l`) |
|---|---|
| this printer, `src/` | 8,976 |
| runtime (`runtime/include`, `runtime/src`) | 6,128 |
| test runner (`runtime/tests`) | 3,087 |

`bin/corpus --target cpp`, the leg `corpus-cpp` of the gate: each program of the corpus, the libraries and the POCs agrees with the engine, digests included, or has a line `cpp` in its `refused`.

A hundred lambdas with blocks inside each other, and a hundred matches, print in 3.5 s together in a debug build (`tests/print.rs`). `LambdaBodyIndentation: OuterScope` in the style is what `clang-format` needs for that: without it 12 levels took over 7 s.

## Open choices

| Question | Chosen | Where |
|---|---|---|
| What the evaluation budget counts | `while` turns and calls of functions that can reach themselves, not every node; in an app turns have no end | `runtime/include/rt/budget.hpp` |
| A rule that stops (`E-CLAIM`, `E-RUNTIME`) in a built app | `error: <code>: <message>`, exit 1 | `libs/cli/real/cpp/run.cpp`, `libs/game/real/cpp/app.cpp` |
| A call to the outside by a task | `<module>::call` of the library that `serves` the handler, on a thread of its own | `libs/cli/real/cpp/waits/calls.cpp` |
| A number argument past 128 bits | not a value of its type (a usage error) | `libs/cli/real/cpp/args.cpp`, `parse_int` |
| `start`'s parameter when its flag is absent and it has no default | the first of 1 and 0 its type admits | `libs/game/real/cpp/args.cpp`, `start_default` |
| Which files a `DrawModelEx` model loads | one per variant of the model's sum, named by the program's public fn from that sum to Text | `libs/raylib/real/cpp/binding.cpp`, `model_names` |
| The store's laws | a stored world must meet every law whose one parameter is the trace | `src/app.rs`, `laws` |

## Limits

- Agreement with the engine was judged on the corpus, the POCs and `tests/programs/` only; statuses and digests agree, messages do not.
- Layout is not linear for every shape: a match on a call that takes a lambda, inside such a lambda, took `clang-format` 1.6 s at 10 levels and 4.4 s at 20.
- The budget is not the engine's: a program that runs long without looping or recursing is bounded by its data alone.
- `provenance.json` names declarations, not the statements inside them.
- A claim is checked again wherever the LIR says so, also where a value has just been checked: nothing is proved and dropped.
- `Text.lower` uses tables taken from the Rust standard library of the toolchain that printed the project, so it lowers as `spec-lang test` does and no better.
- A lambda that is kept (returned, stored) and reaches a state is printed only inside a body whose machine is named `ctx`; another shape is `E-UNSUPPORTED`.
- An empty collection of one type is no value of another here, as it is for the engine: a law with planned faults is `E-UNSUPPORTED` when its task takes a collection of another type than a parameter of the law.
- A pattern into the data of an error is `E-UNSUPPORTED` when it does not say of which type a part is, no record of its module is called so, and those of others disagree.
- The printed checks run on one thread per process; `--shard` splits them. Every gate builds with GCC. Clang 22 takes the checks of every corpus program and both POCs' apps without a warning (`-fsyntax-only`: nothing it built was run); `tests/compilers.rs` keeps the to-do app so, where there is a `clang++`. The generated project needs CMake 3.28, GCC with C++23, POSIX threads, and `clang-format` for its gate; the printer itself needs `clang-format` on the path for `tests` and `app`, and fails with a load error without it.
- An app's parameters and results must be plain data to cross to a library (`rt::Data`); a rule taking a function is refused in an app.
- The raylib runtime links raylib 5.5 from `RAYLIB_ROOT` (default `../../vendor/raylib` from the project); the shader's file names and the asset folder layout are the platformer's, written into the runtime because the card has no form for a resource.

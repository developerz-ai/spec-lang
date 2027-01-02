<p align="center"><picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
<img src="docs/assets/logo.svg" width="132" height="132" alt="The logo of spec-lang: two curly braces as the halves of a loop, and a check mark that shoots out of it">
</picture></p>

<h1 align="center">spec-lang</h1>

<p align="center"><strong>The instant feedback loop for AI authors.</strong><br>
Your AI writes the rules of a program, and the laws that must always hold. Mistakes show at once, before there is software.<br>
What holds is then printed as Rust, TypeScript, Ruby or C++.</p>

<p align="center">
<a href="https://github.com/developerz-ai/spec-lang/actions/workflows/ci.yml"><img src="https://github.com/developerz-ai/spec-lang/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<a href="LICENSE"><img src="https://img.shields.io/github/license/developerz-ai/spec-lang" alt="Licence: MIT"></a>
<a href="src/Cargo.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fdeveloperz-ai%2Fspec-lang%2Fmain%2Fsrc%2FCargo.toml&amp;query=%24.workspace.package.rust-version&amp;label=rust&amp;suffix=%2B&amp;color=b7410e" alt="The Rust version it builds with"></a>
<a href="#maintained-by-developerzai"><img src="https://img.shields.io/badge/maintained%20by-developerz.ai-6f42c1" alt="Maintained by developerz.ai"></a>
</p>

<p align="center">
<a href="#try-it">Try it</a> ·
<a href="docs/learn/README.md">Ten lessons</a> ·
<a href="docs/idea/01-language-card.md">The language on one page</a> ·
<a href="#what-runs-today">What runs today</a> ·
<a href="#proofs-of-concept">Proofs</a> ·
<a href="docs/README.md">Docs</a>
</p>

<p align="center"><img src="play/page.png" width="900" alt="The playground: a ledger program on the left; on the right the law that a transfer neither makes money nor loses it, false after two calls, with the guard that mends it, every step, and the balance before and after"></p>

<p align="center"><sub>From an edit of this ledger to the broken law on the page: 10 ms, the median of 40 edits on an idle runner of GitHub (<a href="play/README.md#numbers">how it was measured</a>). Larger programs take longer.</sub></p>

> **If you are a coding agent**, read the [language card](docs/idea/01-language-card.md) to write a program, or [AGENTS.md](CLAUDE.md) to work on this repository. [llms.txt](llms.txt) lists what to read, in order, with sizes.

## The loop

Write, check, read the one thing that is wrong, take the line that mends it, and again. Nothing is compiled, started or installed on the way, so an agent asks after every change and not at the end.

This program moves money. Three tests of it pass, and it reads fine:

<!-- quote play/examples/ledger.slg "@why("money moves" "  t.steps.all(it.after.balance.values.sum() == it.before.balance.values.sum());" -->
```slg
@why("money moves between two accounts, or not at all")
@uses(balance[from].write, balance[to].write)
@guard(from in balance and to in balance else NoAccount)
@guard(balance[from] >= amount else Insufficient)
pub rule transfer(from: Person, to: Person, amount: Cents) = {
  let sender = balance[from];
  let receiver = balance[to];
  balance[from] = sender - amount;
  balance[to] = receiver + amount;
}

@why("a transfer neither makes money nor loses it")
law money_is_conserved(t: Trace[transfer]) =
  t.steps.all(it.after.balance.values.sum() == it.before.balance.values.sum());
```

A test asks what somebody thought of. A law is asked after every step of random sequences of calls, and finds the case nobody wrote: an account that pays itself. In plain words, for whoever approves a program and reads no code:

```console
$ spec-lang story play/examples/ledger.slg money_is_conserved
Money is conserved  (law ledger.money_is_conserved)
  money_is_conserved: "a transfer neither makes money nor loses it"
  transfer: "money moves between two accounts, or not at all"
  after every step, the sum of the values of balance after is the sum of the values of balance before
  Given    somebody opens bob, with amount 1
  When     somebody transfers bob, to bob, with amount 1
  Then     balance bob is now 2
  It does not hold: law money_is_conserved is false after 2 calls from a reached world.
```

<details><summary>The whole report, with the find as a test to keep</summary>

```console
$ spec-lang test play/examples/ledger.slg
parse   ok       1 file
check   ok       names, types, notes, effects
lint    ok       0 warnings
  ledger
    FAIL    law      money_is_conserved (t: Trace[transfer])        sampled(1 traces of up to 40 steps, 0 from lawful worlds)
        failure[F-LAW]: law money_is_conserved is false after 2 calls from a reached world
          --> play/examples/ledger.slg:26:3-26:79  in ledger.money_is_conserved
           |
        26 |   t.steps.all(it.after.balance.values.sum() == it.before.balance.values.sum());
           |   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
           = counterexample, shrunk from 50 calls to 2 calls, c:765139b23a60
               start    ledger.balance = Map(Bob -> 1)
               reached  ledger.open(Bob, amount: 1);
               call 1   ledger.transfer(Bob, to: Bob, amount: 1);   <- broke here
               changed  ledger.balance[Bob]: 1 -> 2
               as a test:
                 test money_is_conserved_counterexample = {
                   open(Bob, amount: 1);
                   // the trace starts here
                   let before_balance = balance;
                   transfer(Bob, to: Bob, amount: 1);
                   assert balance.values.sum() == before_balance.values.sum();
                 }
           = trace 0 of 200, seed 9585568981012754520 (base seed 0)
    pass    test     ana_pays_bob                                   example
    pass    test     nobody_overdraws                               example
    pass    test     only_accounts_take_part                        example
mends
  ledger.money_is_conserved
    --> play/examples/ledger.slg:26:3-26:79
     = fix: `@guard(from != to else SamePerson)`, a new clause of ledger.transfer: insert `@guard(from != to else SamePerson)` at 15:1 (unknown; 4 checks green)
test    failure  seed 0; 200 traces of up to 40 calls a law
4 checks: 3 passed, 1 failed, 0 blocked in 0.01s
```

</details>

The report offers the line that mends it, tried on every check: `@guard(from != to else SamePerson)`. [The program with it](src/corpus/ledger/ledger.slg), under a better name, is green.

No database, container, network or target compiler took part. The interpreter holds the world in memory; time, chance, faults and everybody outside are inputs it controls. So a mistake in the logic has four places to stop before the first build:

| Stage | Stops | Builds or starts |
|---|---|---|
| parse, check, lint | a wrong form, name, type or effect; a line with two readings | nothing |
| examples and tests | an answer somebody knew | nothing |
| laws | an order of calls, a late message or a crash that nobody thought of | nothing |
| `spec-lang prove` | a value outside its claim, for every input, where the prover finds how; the rest it calls `unknown` | nothing |
| CI | the rest: a printed program that answers otherwise than the interpreter, a toolchain, a device | the software |

How long after a save the first error shows, in seconds: the same mistake planted in the [todo app](pocs/todo-app/README.md) and in the four projects that say the same by hand.

| Mistake | spec-lang | TypeScript | Ruby | Rust | C++ |
|---|---|---|---|---|---|
| an operand is missing | 0.002 | 0.51 | 0.43 | 0.05 | 0.28 |
| a name that nothing has | 0.004 | 1.18 | 1.99 | 0.08 | 0.29 |
| a number for a status | 0.005 | 1.17 | 2.58 | 0.10 | 0.28 |
| a counter that does not move | 0.007 | 1.20 | 2.23 | 0.85 | 1.04 |
| a rule that does nothing | 0.007 | 1.19 | 3.33 | 0.84 | 0.28 |

Measured on 2026-12-24 on a runner of GitHub with four threads, `spec-lang` as it is released, TypeScript 5.9.3, medians of three. One small app: [what is run on each side, and what this does not show](scripts/loop/README.md).

## Try it

With Rust 1.100 or newer and the C compiler that links for it, and [Bun](https://bun.sh) for the last line, since this app is printed as TypeScript:

```bash
cargo install --locked --git https://github.com/developerz-ai/spec-lang spec-lang-cli
spec-lang init coffee --app cli && cd coffee     # stamp cards: two rules, a law, a test, and their app
spec-lang test                                   # green
spec-lang build && out/Coffee/bin/build && out/Coffee/dist/coffee buy ana     # Ana has 1
```

On Linux and macOS every line runs. On Windows `spec-lang` does, `build` too, and the app that it prints does not: for that take WSL, and the spec-lang of Linux in it.

Now make a mistake: take the line `@guard(from != to else SameCard)` out of `cards.slg`, and ask again. The test that somebody wrote still passes. The law does not:

```text
$ spec-lang test
    FAIL    law      no_stamp_is_lost (t: Trace[buy | join])
        failure[F-LAW]: law no_stamp_is_lost is false after 2 calls from a reached world
           = counterexample, shrunk from 42 calls to 2 calls
               reached  cards.buy(Bob) -> 1;
               call 1   cards.join(Bob, to: Bob) -> 2;   <- broke here
               changed  cards.cards[Bob]: 1 -> absent
    pass    test     two_cards_become_one
```

Somebody joined a card with itself, and the stamps are gone. The report, shortened here, also has the run as a test to keep, and the guard that mends the rule.

From there, [ten short lessons](docs/learn/README.md) (`spec-lang explain 1`) lead from a function to an app. A coding agent gets the language, the tools and a test after each change from [the plugin](plugins/spec-lang/README.md): `/plugin install spec-lang --marketplace developerz-ai/spec-lang` in Claude Code, a skill for the others. The playground in the picture needs a checkout and no server: `play/bin/build`, then open `play/dist/index.html`.

## One rule, four languages

A rule of the [todo app](pocs/todo-app/README.md), as it is written:

<!-- quote pocs/todo-app/src/todo/board.slg "@why("finishing is one step" "}" -->
```slg
@why("finishing is one step, and only open work can finish")
@on(cli("done"))
@uses(tasks[no].write, out.write)
@guard(no in tasks else NoTask, tasks[no].status == Open else AlreadyDone)
pub rule done(no: TaskNo) = {
  tasks[no].status = Done;
  out.line(line(tasks[no]));
}
```

And as `spec-lang build` prints it, never edited by anybody. In Ruby:

<!-- quote pocs/todo-app/gen/ruby/lib/todo/board.rb "# rule done (" "end" -->
```ruby
# rule done (todo/board.slg:45)
# @why finishing is one step, and only open work can finish
def self.done(no)
  Spec.rule do
    Todo::Model::TaskNo.check(no, "argument `no`")
    Spec.guard("NoTask") { tasks.key?(no) }
    Spec.guard("AlreadyDone") { Spec::Maps.at(tasks, no).status == Todo::Model::Status::Open }
    self.tasks = Spec.put(tasks, [Spec.key(no), :status], Todo::Model::Status::Done)
    Spec.effect("cli.out", :line, Todo::Render.line(Spec::Maps.at(tasks, no)))
    nil
  end
end
```

<details><summary>In TypeScript</summary>

<!-- quote pocs/todo-app/gen/bun/src/todo/board.ts "/** rule done (" "}" -->
```ts
/** rule done (todo/board.slg:45): finishing is one step, and only open work can finish */
export function done(w: World, no: bigint): null {
  return rt.atomic(w, () => {
    rt.check(model.TaskNo, no, "argument `no`");
    if (!w.tasks.has(no)) rt.fail("NoTask");
    if (!rt.holds(() => w.tasks.at(no).status.kind === "Open")) rt.fail("AlreadyDone");
    w.tasks = w.tasks.update(no, (task) => ({ ...task, status: model.Status.make("Done") }));
    w.fx.out.line(render.line(w.tasks.at(no)));
    return null;
  });
}
```

</details>
<details><summary>In Rust</summary>

<!-- quote pocs/todo-app/gen/rust/src/todo/board.rs "pub fn done(" "}" -->
```rust
pub fn done(m: &mut Machine, no: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::task_no(&no)?,
                "argument `no` of todo.board.done",
            )?;
            if !m.world.tasks.contains_key(&no) {
                return Err(rt::fail("NoTask", vec![]));
            }
            rt::guard(
                rt::catch(|| Ok(
                    rt::list::map_at(&m.world.tasks, &no)?.status
                        == crate::todo::model::Status::Open,
                )),
                "AlreadyDone",
            )?;
            m.set_tasks_at_status(no, crate::todo::model::Status::Done)?;
            let tmp1 = crate::todo::render::line(
                rt::list::map_at(&m.world.tasks, &no)?,
            )?;
            crate::machine::out_line(m, tmp1)?;
            Ok(())
        },
    )
}
```

</details>
<details><summary>In C++</summary>

<!-- quote pocs/todo-app/gen/cpp/src/todo/board.cpp "// rule todo.board.done (" "}" -->
```cpp
// rule todo.board.done (todo/board.slg:45)
// @on(cli("done"))
void done(program::Machine& ctx, slg_program::todo::model::TaskNo no) {
  rt::claim(slg_program::todo::model::valid_task_no(no), "argument `no`");
  rt::guard(rt::contains(ctx.world.tasks, no), "NoTask");
  rt::guard([&] { return rt::at(ctx.world.tasks, no).status == slg_program::todo::model::Status::Open; },
            "AlreadyDone");
  const auto rule = ctx.atomic();
  ctx.assign(
      rt::Place{ctx.world.tasks, [key = no](auto& state) -> decltype(auto) { return (rt::slot(state, key).status); }},
      slg_program::todo::model::Status::Done);
  ctx.use(ctx.out).line(slg_program::todo::render::line(rt::at(ctx.world.tasks, no)));
}
```

</details>

The command line, its help, the JSON store, file locking and the tests around the rule are derived as well. The printed code is not optimised: [measured beside hand-written programs](pocs/todo-app/README.md#results), it is slower.

## What runs today

What is written here runs; what the design wants beyond it is in [the docs](docs/idea/README.md), marked as design.

| | Today | Not yet |
|---|---|---|
| **Language** | types with claims, rules, tests, laws, tasks that wait, events, timers, deadlines, units, money, dates, libraries; [form by form](docs/idea/README.md#what-runs) | what is missing is refused with a code and its place, never guessed |
| **Laws** | `test`: random sequences of calls, cut down to a short one that breaks the law; it reports `sampled`. `prove`: a law that asks something of every state or of every step is proven for every trace, where the prover finds how; where a program's types have few values, any law over calls alone is run on every trace up to a length, and reported as `bounded` | a proof of a law about a trace as a whole, about two traces, with a crash, or where a deadline, a task or an event makes something happen that nobody calls |
| **Proof** | `prove`: types, operations, indexes, `@pre` and `@post` of one body at a time, a call by the contract of what it calls; and laws. A small kernel checks each proof | what a loop keeps from round to round; `Float` and bytes |
| **Backends** | Rust, TypeScript on Bun, Ruby and C++: command-line apps; a game on raylib; and [a server](libs/http/README.md) that keeps its data in a file. The library `cli` stays as it is [through 1.x](docs/STABILITY.md); `game` and `http` may change in a minor version | SQL, phones |
| **For people** | `run`, `repl`, `view`, `story`, `diff`, `explain`, `fmt`; a [language server and grammars](editors/README.md) for editors; the [playground](play/README.md) | |
| **For models** | `edit` by name with the checks it broke, `ask`, `laws`, `edges`, `fill`, `mcp`, with [a skill and a plugin](plugins/spec-lang/README.md); replies as `--json` | a trial that measures whether it helps; the [harness](scripts/trials/README.md) for it is there |
| **Packages** | the [libraries](libs/README.md) of this repository | a way to add one of somebody else |

## Proofs of concept

Each is one program in spec-lang, printed in Rust, TypeScript, Ruby and C++; its page says what judges it. The smallest, [todo-app](pocs/todo-app/README.md), is also written by hand in the four languages, for comparison.

<table>
<tr>
<td width="33%" valign="top"><a href="pocs/chess/README.md"><img src="pocs/chess/page.png" alt="A chess board after four moves, a bishop picked up and its squares marked"></a><br><strong><a href="pocs/chess/README.md">chess</a></strong>: the full rules, held against published counts of the ways to make n moves and the legal moves of another program; an opponent that chooses alike in four languages</td>
<td width="33%" valign="top"><a href="pocs/sheet/README.md"><img src="pocs/sheet/page.png" alt="A spreadsheet; the selected cell sums a framed column"></a><br><strong><a href="pocs/sheet/README.md">sheet</a></strong>: a spreadsheet: a formula language of its own, recalculation in the right order, undo</td>
<td width="33%" valign="top"><a href="pocs/together/README.md"><img src="pocs/together/web/page.png" alt="Two editors with the wire between them cut"></a><br><strong><a href="pocs/together/README.md">together</a></strong>: a text that several people edit with no server; the laws of a published paper, asked of every history that is drawn</td>
</tr>
<tr>
<td width="33%" valign="top"><a href="pocs/platformer/README.md"><img src="pocs/platformer/assets/out/preview-large.png" alt="A small 3D platform game: the hero, a crawler, gems and a flag"></a><br><strong><a href="pocs/platformer/README.md">platformer</a></strong>: a 3D game with a fixed tick over raylib, a C library, compared pixel by pixel</td>
<td width="33%" valign="top"><a href="pocs/drone/README.md"><img src="pocs/drone/flight.svg" alt="The height of a drone over 33 seconds, and the wind"></a><br><strong><a href="pocs/drone/README.md">drone</a></strong>: physics in units, a controller, and a flight in the wind that is the same to the last bit in four languages</td>
<td width="33%" valign="top"><a href="pocs/consensus/README.md"><img src="pocs/consensus/page.png" alt="Five servers with their logs after 21 moves; under them, in red, the guarantee of the paper that is broken"></a><br><strong><a href="pocs/consensus/README.md">consensus</a></strong>: Raft. The network and the crashes are moves of the program, the five guarantees of the paper are its laws, and thirteen known mistakes are planted and noticed</td>
</tr>
</table>

[shop-api](pocs/shop-api/README.md) has no picture and is a shop that listens, by the library `http`, which a minor version may still change. 400 requests get the engine's own answers from each, and what was answered is there after a `kill -9`.

## Why

Coding agents should work on logic. Before one rule can be checked, many projects need compilers, packages, a database and a server. The same rule is written again in schema, service, route, client and job, and a missed case shows in CI or later.

spec-lang virtualises the world. The engine stands in for the database, the disk, the network, the clock and everyone else, so the logic meets the real world once, on the way to production:

```text
idea -> logic in spec-lang, checked in memory -> CI builds and tests the real thing -> production
```

It is a language because that logic needs one meaning: two possible behaviours are a question of the compiler, never a guess. The compiler is deterministic, and no model runs in it. The whole argument, and what would prove it wrong: [the thesis](docs/idea/00-thesis.md).

## Where it fits

A prediction from reading [real codebases](docs/idea/16-corpus.md), not a result. [The whole table](docs/idea/00-thesis.md#where-it-fits), with reasons:

| | |
|---|---|
| **Best** | money and orders; lifecycles with deadlines; records with permissions in every layer; webhooks, retries, jobs |
| **Good** | rules of games, simulations, protocols; one logic on several platforms |
| **Weak** | one-off queries and scripts, plain algorithms, odd third-party APIs |
| **Not for** | visual design, data exploration, training models, SIMD kernels, a small app that already works |

If the same rule would be written in three places, or getting it wrong costs money, data or safety, it may pay. For one small feature it does not: the language card costs a model more to read than that feature saves ([what is known so far](docs/idea/19-density-and-experiments.md#what-is-known-so-far)). Whether a language beats the same ideas as a TypeScript library is [an experiment that has not run](docs/idea/19-density-and-experiments.md#the-arms). If it does not, the library is what we ship.

## How it is built and checked

The toolchain is one Rust workspace, [`src/`](src/README.md): parser, checker, interpreter, prover, a typed tree that all printers read, and one printer for each language. The interpreter is the authority on meaning.

- **The judge.** [Every program of the corpus](src/corpus/README.md) and every proof of concept runs in the interpreter and in each printed language, and the answers are compared check by check. A form that one language cannot keep is refused by its printer, with a code and its place, and the corpus lists which programs that meets.
- **One gate.** `bin/check` runs the same checks on a laptop and in CI, and skips what has not changed since it was green.
- **This page too.** The outputs and the code quoted above are compared with the tool and the files at every change.

Design choices that are hard to take back are [decision records](docs/decisions/README.md).

## Taking part

[CONTRIBUTING.md](CONTRIBUTING.md) goes from a clone to a merged change, in the commands of the project. The most useful thing you can send is a small program that gets [a wrong answer](https://github.com/developerz-ai/spec-lang/issues/new?template=wrong-answer.yml). A way out of the interpreter, a printed app that lets something through or a false `proven` is [a vulnerability](SECURITY.md), and is reported privately. What a version promises: [stability](docs/STABILITY.md).

## Maintained by developerz.ai

[developerz.ai](https://developerz.ai) reviews every pull request here that is no draft: it comments on lines, may ask for changes, and looks at each push again. It approves nothing, merges nothing, closes nothing, writes no code and opens no issues; [its configuration](.dz/maintainer/maintainer.yml) has one key for each. People decide what lands. Much of the code and the prose is written by coding agents; their commits name the model.

## Licence

[MIT](LICENSE)

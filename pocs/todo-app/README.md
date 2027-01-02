# todo-app: one spec, four backends

> **Two ways out of one source.** 250 lines of spec-lang in [`src/`](src/), and 76 of tests, become a command-line program in Rust, TypeScript on Bun, Ruby and C++, twice. In [`gen/`](gen/) `spec-lang build` prints them. In [`out/`](out/) four model sessions wrote them by hand, before there was a compiler, as the answer it is measured against. One suite judges all eight byte for byte, and `spec-lang test` checks the source itself.

## The source

```text
src/
  todo/model.slg            Title, Tag, TaskNo, Status, Priority, Task: data and claims
  todo/render.slg           one line per task, ranking
  todo/board.slg            the state and eight rules: add list done reopen rename remove clear stats
  todo/laws.slg             what holds after any sequence of commands
  todo/tests/scenarios.slg  scenarios, and one property
  apps/{rust,bun,ruby,cpp}.slg   the only files that differ: @target(...)
```

A rule, as written:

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

A law, and the app that picks a target:

<!-- quote pocs/todo-app/src/todo/laws.slg "@why("a number is never reused")" "  t.states.all(w => w.tasks.keys.all(it < w.next_no));" -->
```slg
@why("a number is never reused")
law numbers_below_next(t: Trace[Change]) =
  t.states.all(w => w.tasks.keys.all(it < w.next_no));
```

<!-- quote pocs/todo-app/src/apps/rust.slg "@why("the board as one static binary")" "]);" -->
```slg
@why("the board as one static binary")
@target(rust)
@bin("todo")
@store(file(".todo.json"))
app TodoRust(rules: [
  board.add, board.list, board.done, board.reopen, board.rename, board.remove, board.clear,
  board.stats,
]);
```

Not written anywhere in `src/`: argument parsing, `--help`, exit codes, the JSON store, file locking, atomic writes, the store's strict reader. The [`cli` vocabulary](docs/cli-vocabulary.md) derives them; the [contract](docs/contract.md) fixes their bytes.

## What its laws see

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law but `refusal_changes_nothing` ([why](mistakes/unplanted.json)), a line or two of `src/` that are changed. `bin/check planted` makes one at a time in a copy of the program, and every check beside it has to turn red. On seeds 0 to 9 each did.

| Planted mistake | Seen by |
|---|---|
| a number is given twice | `numbers_below_next` |
| the next number is how many there are | `next_only_grows` |
| `rename` gives every task the title | `others_untouched` |
| `clear` removes every task | `clear_keeps_every_open_task` |
| `stats` clears what is done | `reads_change_nothing` |
| a task says another number than it stands under | `stored_under_its_number` |
| a number that is not there is removed | `scenarios.unknown_numbers_are_refused` |

Nothing in `src/` can break `refusal_changes_nothing`: the language takes back what a refused rule has written.

## Written by hand

The same rule in two of the four; [Ruby](out/ruby/lib/todo/board/done.rb) and [C++](out/cpp/src/board/done_reopen.cpp) have it too:

```rust
// out/rust/src/board/done.rs
pub fn done(world: &mut World, out: &mut Out, no: TaskNo) -> Result<(), Refusal> {
    let task = world.tasks.get_mut(&no).ok_or(Refusal::NoTask)?;
    if task.status != Status::Open {
        return Err(Refusal::AlreadyDone);
    }
    task.status = Status::Done;
    out.line(Line(task));
    Ok(())
}
```

```ts
// out/bun/src/board/done.ts
export function done(w: World, no: TaskNo): Outcome {
  const t = w.tasks.get(no);
  if (t === undefined) return refuse("NoTask");
  if (t.status !== "Open") return refuse("AlreadyDone");
  const changed = Object.freeze({ ...t, status: "Done" as const });
  return commit(withTask(w, changed), [line(changed)], undefined);
}
```

Each is laid out as a production project: `model/ render/ board/` (pure), `cli/` (parameter table, parser, help, exit codes), `store/` (strict JSON reader, canonical writer, `flock`, atomic replace), and tests that translate every `@cases`, every `test` by name and every `law` as a seeded property test. Each folder's `NOTES.md` lists its open choices and its optimizations, with the fact of the source that licenses each one.

## Printed by the compiler

`bin/regen` runs `spec-lang build` for each app into `gen/<backend>/`; `bin/regen --check`, part of the gate, fails when the committed output is not what the source builds. Generated files name the declarations and `.slg` lines they come from. The printers know no program and no library ([009](../../docs/decisions/009-one-compiler-any-language.md)).

## Results

| | Rust | TypeScript (Bun) | Ruby | C++ |
|---|---|---|---|---|
| Written by hand by | Claude Fable 5.2 | Claude Opus 5.5 | Claude Fable 5.2 | Claude Opus 5.5 |
| Parity cases, by hand and printed | 76/76 and 76/76 | 76/76 and 76/76 | 76/76 and 76/76 | 76/76 and 76/76 |
| Product / test lines, by hand | 2233 / 1554 | 1161 / 1038 | 1106 / 1056 | 2154 / 1051 |
| `spec-lang build` | 103 ms | 68 ms | 26 ms | 28 ms |
| Program, by hand and printed | 1.3 and 0.8 MB | 163 and 163 MB, runtime included | interpreted | 0.9 and 0.6 MB |
| Median per command, by hand and printed | 0.4 and 0.7 ms | 4.7 and 6.1 ms | 12.6 and 21.8 ms | 0.3 and 1.2 ms |
| `stats` on 100,000 tasks, by hand and printed | 16 and 349 ms | 124 and 971 ms | 968 and 4189 ms | 20 and 424 ms |

All eight together pass the `--mix` run, where each step of a case runs on the next program against one shared store, and a race of 80 concurrent `add`s spread over the eight, with numbers 1 to 80 and none lost.

Method: 2026-12-25, a runner of GitHub (`ubuntu-24.04`) with nothing else on it. Lines from `bun scripts/stats/loc.ts` (non-blank, test by path; Rust inline test modules count as product). Times per command from `bun scripts/parity/run.ts`: wall time of each process, start included, median of 189 runs on small stores. `spec-lang build` and `stats`: median wall time of 5 runs, `stats` on a store of 100,000 tasks, a third of them done. Why the printed programs are slower was not profiled. Writing by hand took 13 to 20 minutes for each backend, as the harness recorded it, with one change of course on the way; not a controlled measurement.

What the projections found is in [findings.md](findings.md).

## Run it

```bash
bin/setup                                  # check toolchains, install deps, build all eight
bin/todo rust add "ship the POC" --priority high --tags work
bin/todo ruby list                         # same store, another language
bin/check                                  # the gate: spec-lang test, gen/ current, eight backend gates, parity
bin/regen                                  # rebuild gen/ from src/ with spec-lang build
```

For agents: [CLAUDE.md](CLAUDE.md), the commands in `.claude/commands/`, the `projector` and `parity-reviewer` agents.

## Limits

- Models wrote every file under `out/`, and the runtimes in `libs/cli/real/` (store, lock, argument engine) were lifted from there, so both sides can share a mistake. The compiler derives the domain, the command table, the help text and the tests. The contract is written by hand.
- The tests of the hand-written backends were translated by the session that wrote the code.
- Parity covers the transcripts of `parity/cases`. Behaviour no case pins can differ; [findings](findings.md) lists the known differences.
- One small program. Size, change over time and teams are not tested.
- Times are of one machine. Those per command compare start-up more than anything else.

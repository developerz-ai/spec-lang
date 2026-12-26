# The hunts

> **Status `As of 2026-12-26`.** Two programs that ask about programs nobody would write, drawn from a seed. `src/bin/hunt` holds the sides against each other, `src/bin/hunt-tries` the check of repeated steps against what a run does.

What each asks and when it runs stands in [`src/README.md`](../../src/README.md), and what the check promises in [decision 023](../../docs/decisions/023-a-call-is-known-by-its-number.md). This page says what `hunt-tries` does not draw, for a rule of the check that no shop comes to is asked by nobody here.

| File | Has |
|---|---|
| `run.ts`, `program.ts`, `sides.ts` | `hunt`: the command, what is drawn, and who is asked |
| `shrink.ts` | cuts a find down to the smallest that still is one |
| `tries/shop.ts` | the shops of `hunt-tries`; `tries.test.ts` names the forms that have to come up |
| `tries/world.ts` | which answers are lost, and what two runs have to agree in |
| `tries/run.ts` | the command |

## What the shops have

A record that is read, changed by `with` and put back, to its place or to that of another; one that stands under its own number, found by it; an entry, a value or a key of a loop, in the task and in a step; a step with a key, a guard, both or none; a guard of the task and of one that it calls; two calls at a time, a race with the clock, the same asked once more at once under the same key or another one, a whole task in a `try_call`; a key of a call as a text, a name, a function, a map that is changed, chosen or taken apart, out of a reply that is kept, with `run.key`; a second address; somebody who is only looked at; a task that is started and goes on beside this one, and one who listens.

## Limits

What the check has a rule for and no shop has. The cases `src/golden/E-OPEN/retry-*` have most of it, each written by hand:

- **What is another in each try by itself**, so that two runs cannot be held against each other: `now()`, `random`, `Id.fresh()`, `run.attempt`, `run.due`.
- **What is wrong without a lost answer too**: one key for two calls that ask for different things, one thing asked for under two keys in every run.
- **How a call says its key otherwise**: a header with another name beside `Idempotency-Key`, a handler of the program's own with `@known_by`, a map that comes as an argument.
- **Values**: numbers of a type `Id`, a pattern that takes a record or a variant apart by the names of its fields, tuples, options and lists inside a list, a function kept in a name, a lambda with a block, an item of a list by a number that a loop has moved on.
- **Writes**: a method that changes a part of a state, a list that loses an item, a key that was drawn.
- **Tasks**: a value that a task returns, `@within`, `exhausted:`, `@assume`, a start of a task without a key, one that is too large to be read.
- **What is no try at all**: an answer that comes late, a crash, a rule of somebody else in between.

Measured on 2026-12-26 with the coverage of LLVM: 1,500 shops of one seed ran 90% of the lines of `src/crates/check/src/repeat`, the golden cases 93%, both together 95%. A line that ran is not a rule that is right: it says where nobody has looked, and no more.

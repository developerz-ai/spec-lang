# 018 A tenant is checked, never filtered

**Status:** accepted, 2026-12-23. `spec-lang test` checks it before anything runs; the engine and every printer run a program with the note as they run it without.

**Decision.** `@tenant(owner)` on a record says whose each one is, and does nothing. What is made of a row goes to whoever the row is of, and to nobody else. Where that is not seen, the program is refused with `E-LABEL-FLOW` at the place where the row leaves, and the filter is the edit:

<!-- slg E-LABEL-FLOW -->
```slg
use web;

@tenant(owner)
entity Task(owner: Id[User], title: Text, done: Bool = false);

query mine(by: Id[User]) -> List[Task] = Task.values.filter(it.owner == by and not it.done);

query open(by: Id[User]) -> List[Task] = Task.values.filter(not it.done);
```

`mine` passes. `open` is refused, and offered `it.owner == by and ` in front of `not it.done`.

| Question | Answer |
|---|---|
| who is answered | `by`. What takes no `by` and may be called from outside answers somebody nobody knows, who may have no row. What takes none and is called from the program alone hands its rows on, and whoever calls it answers for them |
| whose rows are theirs | those whose field is `by`; or, where it is of another type, those whose field is the one of that type in the row a state has under `by` (`users[by].org`); or those whose field is in `f(by)`, with `@tenant(org, of: f)`: said of the field, `row.org in f(by)`, or of whoever it names, `by in f(by) and row.org == by`. Several fields, or none, is `E-OPEN` |
| what shows it | `==` and `in` in `@access`, `@guard`, `if`, `and`, the predicate of `filter` `any` `all` `find`, and in a `fn` that any of these calls |
| where a row leaves | a reply, a page, whether a call is refused and the data of its error, an event, a task, a handler, a `foreign` body, a state, a row of another tenant |
| what refuses a call | whatever ends it: `@access`, `@guard`, `fail`, an entry that is not there, and what no `else` handles: a broken `@pre`, `@post` or `assert`, a value that is none of its type, a number that is none |
| what of a row counts | all that is made of it: a count, a position, that there is one |
| what is no reason | the `@access` of a state, which leaves rows out for a `fn` and not for a rule |

**Why.** [05](../idea/05-effects-and-trust.md) had the note add the filter, "the author did not write it". Then a forgotten filter is not wrong, and that hides the leak:

```slg
use web;

@access(owner -> all)
entity Task(owner: Id[User], title: Text, done: Bool = false);

@access(true)
query open(by: Id[User]) -> List[Task] = Task.values.filter(not it.done);

rule first_open(by: Id[User]) -> Text = {
  for task in Task.values.filter(not it.done) { return task.title; }
  return "nothing";
}
```

This runs today: the `@access` of a state is such a filter, for whatever is a `fn`. `open(bob)` leaves out what is ana's, its test is green, and who reads the line learns that it gives all open tasks. The same line in `first_open` does, and bob is told the title of ana's. Nothing in either text says which of the two it is. A filter in rules as well would only move it: `Task.size + 1` is then the next free number of one caller, and two rows get it. A line that says whose rows it wants means the same wherever it stands, to a reader and to a backend that turns it into a query.

**Rejected.** *Put the filter in and say so in a report*: the report is read by nobody on the day it matters. *Refuse at run time*, when a row of somebody else is in a reply: the caller learns that there is one, and the author learns it from a user. *Leave it to the law over two traces* ([013](013-a-law-over-two-traces-is-searched.md)): it finds a leak it draws, and never says that there is none. *Let one bit through, as for `@secret`*: whether a call is refused is the usual way to ask if a name is taken, so for a row of another tenant it is a leak like any other. *Take the `@access` of a state for a reason*: then the line above passes in the query, and is a leak the day it is moved.

**Cost accepted.** The filter is written each time. What cannot be shown is refused though it may be harmless: a webhook that finds a row by its id and has no `by`, a report over all tenants, a row that is handed to another owner with what is in it, a mail that is sent only if a row says so. There is no way to let one of them through yet, and it will be one that is written and listed.

**Revisit when** programs of others keep getting refused for a flow that is safe and of one shape, or when a declassification such as `@reveals` is built.

**Not claimed.** That nobody changes a row of somebody else: `@access` says who may write. That nobody learns anything: how long an answer takes, its size on the wire, what a `foreign` body does and what stops at the engine's own bounds, such as an `Int` of more than 128 bits, are not looked at. That `f` of `of: f` gives the right set, or that the `by` a backend hands in is who asks. That the check is proven: it is a pass over the program, tried on planted leaks (`src/golden/E-LABEL-FLOW/tenant-*`), beside a law over two traces (`src/corpus/types-tenants`) and on rules drawn at random, where each one that passes is run in two worlds that differ in the rows of others (`src/crates/testing/tests/tenants.rs`). It is no part of the kernel of [010](010-built-in-prover.md).

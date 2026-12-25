---
name: slg
description: Writes, changes, tests and reviews spec-lang. Use for a `.slg` file, a slg code fence, a directory with a `spec-lang.lock`, or when somebody wants rules, laws or a state machine checked before there is code.
---

# Writing spec-lang

Rules, states, laws and tests are the source; `spec-lang build` prints Rust, TypeScript, Ruby or C++ from them. It is in no training data, so what you remember of it is a guess. Read it first: the tool `explain` with `topic: "language"`, or `spec-lang explain language`, is all of it in ten small programs.

A step names a tool of the server `spec-lang`, a command for whoever has only a shell, or both. No `spec-lang` on this machine? Its [releases](https://github.com/developerz-ai/spec-lang/releases) have it.

## The loop

| Step | Tool | Command |
|---|---|---|
| 1. A new project, once | | `spec-lang init <dir>` |
| 2. Types, a `state`, one rule, one test of it, one law: a file `shop.slg` is the module `shop` | | |
| 3. Check and test, after every change | `test` | `spec-lang test` |
| 4. Read the first thing that is wrong: the input, what came, what was wanted, the fix | `edit` with `fix` | |
| 5. The next rule, the same way | `edit` | `spec-lang help edit` |
| A small `fn` whose types and `@cases` stand, `= ?name` for its body | `fill` | `spec-lang fill <name>` |
| 6. The rows at the limits of a rule | `edges` | `spec-lang edges <rule>` |
| 7. What nobody has decided, for the person you work for | `ask` | `spec-lang ask` |
| 8. What was always so and stands nowhere: the law that is missing | `laws` | `spec-lang laws` |
| 9. Whether the change may go into its branch, before you say it is done | `land` | `spec-lang land main` |

While you mend, `test` with `fail_fast: true` (`spec-lang test --fail-fast`) ends at the first check that fails, the nearest to your change, and says how many it did not run. Those are not green: before step 9, and before you say that it is done, run all.

A red check says that the rule or the check is wrong, not which. Decide by what was asked for. A test or a law that asks for less, so that it is green, is the one wrong answer. Two possible behaviours is a question, never a guess.

A word you miss: `explain` with what you would call it (`class`, `cron`, `try`), or with an error code.

## What is written otherwise here

| By habit | Here |
|---|---|
| `class`, `struct`, `enum` | `type Order(item: Text, cups: Int);` and `type Size = Small \| Large;` |
| `a && !b \|\| c`, `x += 1`, `c ? a : b` | `a and not b or c`, `x = x + 1;`, `if c then a else b` |
| `null`, `T \| null`, `x!` | `none`, `Option[T]`, `x else v` |
| `throw`, `try`, `require` | `fail Name;`, `x else v`, `@guard(condition else Name)` before the rule |
| `xs.length`, `xs.isEmpty()`, `xs.any(late)` | `xs.size`, `xs.size == 0`, `xs.any(late(it))` |
| `xs.first` that may be missing | `xs.find(p)`, `xs.get(0)`: an `Option`. `xs.first` and `m[k]` fail with `Missing` |
| `{}` for a map, `m.filter(..)` by key | `Map()`, `m.entries.filter(e => e.key == k)`: a map alone goes over its values |
| `break`, `continue` | go over less: `for x in xs.filter(p) { .. }` |
| `for c in text`, `parseInt`, `endsWith` | `use text;`, then `text.chars(t)`, `text.int(t)`, `text.ends_with(t, end: x)` |
| `now()` in a function | only a rule reads the clock: a `fn` takes `at: Time` |
| a timer, a status column | `@on(every(1h))`; a `flow` with an `@edge` for each move, `after: 30min` where time makes it |
| mocks, `beforeEach` | `@given(stock -> 3, clock.at(0s))`, `clock.advance(1h);` |
| a last expression as the value of `{ }` | `return x;` |

`@why("..")` on a `pub` rule and on a law says the reason in the words of whoever wanted it. A `pub` rule says in `@uses(..)` what it writes and reads; leave it out and the message has it.

## In the repository of spec-lang

1. The card, `docs/idea/01-language-card.md`, is the language. Nothing overrides it; a change of the language begins there.
2. One shape: `{@note(args)} [pub] kind Name[generics](data) -> Result = body`. A new idea is a kind or a note, never new syntax; `( )` carries only data you invent.
3. Every `slg` fence must parse: `bin/slg-check <file>`. What is not source is a `text` fence. A change of `docs/idea/25-grammar.md` needs a decision record.
4. A question that stays open goes under the doc's Limits or into a decision. A program that runs end to end belongs in `pocs/<name>/`: `bin/new-poc <name>`.

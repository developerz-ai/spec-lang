# Reviewing spec-lang

The reviewer reads this file, at the base branch, on every review. `CLAUDE.md` and `docs/idea/01-language-card.md` ("the card") are the authority; this is what they mean for a diff. Kept under 12,000 characters.

## What this repository is

A language whose source is checked and tested by an interpreter and printed as Rust, TypeScript, Ruby and C++. `src/` is the toolchain (a Rust workspace), `src/corpus/` the programs that judge it, `libs/` libraries written in the language with a runtime per target, `pocs/` two real programs built into every target, `docs/` the design.

The interpreter (`crates/engine`) is the authority on meaning. The LIR evaluator and the four printers must give its status on every check of every corpus program; `src/bin/corpus` compares them. A wrong meaning in the engine is therefore copied everywhere and agreed on by every judge: review the engine and the type rules hardest.

## Must fix

**A silent wrong answer.** A form the toolchain does not implement is refused with `E-UNSUPPORTED` at `file:line`. Skipping it, guessing, or printing something close is the worst defect here.

**Disagreement with the card.** Behaviour the card, `25-grammar`, `30-type-rules` or `28-standard-library` states differently, without that doc changed in the same pull request. The card wins over every other doc.

**A choice made quietly.** Where the docs allow two behaviours, the code picks one and the list "Open choices" in `src/README.md` (or the crate's README) says which and where.

**Nondeterminism.** `HashMap` or `HashSet` order reaching output, the clock, a thread's identity, an RNG other than the seeded one, a report that depends on `--jobs`.

**A weaker judge.** A corpus check deleted, loosened, or made true of everything; a mutant's survival accepted without a word; a golden file regenerated with the bug in it; a leg taken out of `scripts/gate/legs.ts`, or its `inputs` narrowed below what its command reads (then a stale green is trusted).

**A name in Rust.** A program's or a library's name in `src/crates/`: libraries are data (`libs/<name>/`).

**A diagnostic outside the registry.** Every code is in `crates/diag/codes.md` with a span, what was expected and what was found.

**Panics in library code.** `unwrap`, `expect`, `panic!`, unchecked indexing or recursion a user's program can reach.

**Private things.** A home directory, host, private repository, client or person in any tracked file. This repository is public.

## Worth a comment

- Printed code that evaluates in another order, wraps an integer, counts text in bytes or UTF-16 units, or leaves the world changed after a failure.
- A second way to do something that has one: a shim, a flag, a parallel syntax.
- A form added to the grammar for one domain. Domains add kinds, notes and handlers through `libs/`.
- Logic copied between crates, above all between printers, that belongs in the LIR.
- A feature with no corpus program that would fail without it.
- A doc that calls something built when it is not, a number with no method, a design doc without `## Limits` at the end.

## Never flag

- Large pull requests: a slice lands whole here, on purpose.
- Two evaluators, `crates/engine` and `crates/lir/src/eval`: they are kept apart so they can disagree.
- `pocs/*/gen/`: compiler output. Name the printer instead.
- `pocs/*/out/`: written by hand as a reference, not generated.
- `Int` as a checked 128-bit integer in the engine, Rust and C++, and unbounded in TypeScript and Ruby: a listed choice.
- Exceptions in printed Ruby, TypeScript and C++ for a language failure.
- Dense prose and tables in `docs/` and `CLAUDE.md`: written for models.

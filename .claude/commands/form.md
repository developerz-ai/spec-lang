---
description: Build one form of the language, or take it out, through every side: card, engine, LIR, four printers, docs, editors.
argument-hint: <the form, as in "index of two" or E-UNSUPPORTED/index-several>
---

# /form

Done means: a corpus program fails without it, every side agrees on every check, its mistakes have golden cases, and the status table is true. A form that runs on the engine alone is not done unless its row says so.

1. **Is it wanted?** The card and `docs/idea/25-grammar.md` promise it, or `CLAUDE.md`'s admission test passes. A second way to say something leaves the language instead: `/decision`, a diagnostic that says what to write, the golden case moves to its code.
2. **Pin it first.** `src/corpus/<area>-<what>/`: the smallest program that shows it, with the edges (empty, largest, failure in the middle of a rule). `src/golden/<CODE>/<name>/`: one case for each way to get it wrong.
3. **Front end.** `src/CLAUDE.md`, "Where things are", names the file for each step: grammar and parser, `ir`, `types`. When it can become forms that exist, do that before the LIR: every printer then has it for nothing.
4. **Engine**, then `bin/slot bin/test engine <filter>`.
5. **LIR** and its evaluator, by the engine's digests. A printer that lacks the form refuses it by name in its `pending.rs`; the program's `refused` file says so.
6. **Printers**, one after the other: `src/bin/corpus <program> --target rust|ts|ruby|cpp`. Take the language's line out of `refused` as it turns green.
7. **What people read.** The row in `docs/idea/README.md`, one row a form; the README of each crate; `spec-lang explain` when there is a new word; `editors/` when there is a new token.
8. **Whole columns on GitHub:** `bin/try corpus-rust corpus-ts corpus-ruby corpus-cpp rust-lint rust-engine`, and `src/bin/lark-diff 1 2000` when the grammar changed.

The form: $ARGUMENTS

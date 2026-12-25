---
description: Start a runnable proof of concept under pocs/<name>/: program, laws, printed backends, known answers, gate, CI.
argument-hint: <name> <what it should prove>
---

# /poc

A POC exists to find where the language is wrong. Done means its `bin/check` is green and `findings.md` says what was learned, including what argues against the idea.

1. Read `docs/pocs/README.md` (the method) and `pocs/todo-app/README.md`, `CLAUDE.md`, `findings.md` (a finished one).
2. `bin/new-poc $1` writes `pocs/$1/`: a small program, its four printed backends in `gen/`, known answers in `vectors/`, `poc.json`, the gate. It is green as written. `bin/check` and CI find it by its folder; nothing else is to be registered.
3. Write the program in `src/`, laws beside what they are about; `spec-lang test src --deny warnings` green after every step. For every law, the mistake it is there for goes into `mistakes/table.json`, and `bin/check planted` sees it caught: the table in the README.
4. Write what is known from outside in `vectors/*.txt`, with `# from:`, before trusting any backend. The format is in `scripts/poc/transcript.ts`.
5. `bin/regen` after each change of `src/`; `bin/check spec`, then `bin/check apps`. What a person sees (a page, a terminal) is a thin shell round the printed program and decides nothing.
6. `poc.json` holds `tools`, what the gate needs installed, and `programs`, each backend's built program. A step of its own goes into `bin/check` as `apps_need` or `parity` (`scripts/lib/poc.sh`).
7. `findings.md` (Result, Spec errors, Surprises, Numbers with method, Verdict, Limits) and a row in `docs/pocs/README.md`.

What to prove: $ARGUMENTS

# sample POC

One spec-lang program in `src/`, printed by `spec-lang build` into `gen/<backend>/`.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| Laws first | for every law, plant the mistake it is there for and see it caught; the table is in `README.md` |
| Vectors come from outside | a file in `vectors/` says `# from:` where its answers are known from; a backend never edits one to pass |
| A finding is the result | what the language or the toolchain got wrong goes to `findings.md` |

`bin/check` is the gate (`spec`, `apps` or both), `bin/check --help` in the root lists the repository's.

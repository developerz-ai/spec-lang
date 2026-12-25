# sample POC

One spec-lang program in `src/`, printed by `spec-lang build` into `gen/<backend>/`.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| Laws first | for every law, the mistake it is there for goes into `mistakes/table.json`; `bin/check planted` sees it caught |
| Vectors come from outside | a file in `vectors/` says `# from:` where its answers are known from; a backend never edits one to pass |
| A finding is the result | what the language or the toolchain got wrong goes to `findings.md` |

`bin/check` is the gate (`spec`, `planted`, `apps` or all of it), `bin/check --help` in the root lists the repository's.

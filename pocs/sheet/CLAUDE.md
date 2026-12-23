# sheet POC

A spreadsheet in `src/`, printed by `spec-lang build` into `gen/<backend>/`, with a page over the printed TypeScript.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| Laws first | for every law, plant the mistake it is there for and see it caught; the table is in `README.md` |
| Two ways to one answer | `sheet/plain.slg` says what a sheet is worth with no care for time, `sheet/book.slg` works it out fast; a change of meaning goes into both, a change for speed into the second only |
| Every rule that writes is traced | the first two laws of `sheet/laws.slg` name every rule that can write; a new one goes into `Edited`, or traces of the others start in sheets that are none |
| Vectors come from outside | `vectors/*.txt` says `# from:` where its answers are known from; a backend never edits one to pass |
| The shells decide nothing | `libs/pipe/real/` and `page/` pass input on and draw; a question of theirs is a function in `src/` |

`bin/check` is the gate (`spec`, `apps` or both). `bin/sheet rust '=SUM(A1:A9)' < in.csv` runs one backend, `bin/page` serves the page, `bun mistakes/plant.ts` replays the planted mistakes.

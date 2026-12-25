# chess POC

The rules of chess in `src/`, printed by `spec-lang build` into `gen/<backend>/`, with a page and the parity run over them in `scripts/`.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| A position is a value | `current` is the only board there is; verdict and legal moves are asked for, never stored |
| Laws first | for every law, the mistake it is there for goes into `mistakes/table.json`; `bin/check planted` sees it caught |
| A new exception | gets a line in `src/chess/tests/rules.slg`, and a law if one can be said |
| Vectors come from outside | `vectors/*.tsv` name their source; a backend never edits one to pass |
| The page decides nothing | `scripts/` draws and passes on input; whether a move may be made is asked of the program |

All of `spec-lang test src --no-cache` stays under 10 s of processor time. What needs more, a deep count or a long game, goes to `vectors/` for the printed programs.

`bin/check` is the gate (`spec`, `planted`, `apps` or all of it).

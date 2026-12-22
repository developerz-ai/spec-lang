# chess POC

The rules of chess in `src/`, printed by `spec-lang build` into `gen/<backend>/`, with a page and a terminal over them in `shell/`.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| A position is a value | `current` is the only board there is; verdict and legal moves are asked for, never stored |
| Laws first | for every law, plant the mistake it is there for and see it caught; the table is in `README.md` |
| A new exception | gets a line in `src/chess/tests/rules.slg`, and a law if one can be said |
| Vectors come from outside | `vectors/*.tsv` name their source; a backend never edits one to pass |
| The shell decides nothing | `shell/` draws and passes on input; whether a move may be made is asked of the program |

All of `spec-lang test src --no-cache` stays under 10 s of processor time. What needs more, a deep count or a long game, goes to `vectors/` for the printed programs.

`bin/check` is the gate (`spec`, `apps` or both).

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

Sample the laws less than by default while you work: `"$(../../bin/toolchain)" test src chess.laws --traces 12 --steps 20`. A step asks for every legal move of a position.

`bin/check` is the gate (`spec`, `apps` or both).

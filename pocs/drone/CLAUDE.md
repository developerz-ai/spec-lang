# drone POC

A small aircraft in a vertical plane: its physics, its pilot and its wind in `src/`, printed by `spec-lang build` into `gen/<backend>/`.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| Laws first | for every law, plant the mistake it is there for and see it caught: a row of `mistakes/table.json`, replayed by `bin/check planted [name]` |
| A flight is dear | on the engine a second of flight is 50 samples and about 60 ms; a law flies 100 times. All checks together stay under 60 s of processor time |
| Two programs, one description | `model/flight.py` is written from README.md, not from `src/`. A change of the physics or the pilot goes into both, and the numbers of `drone/flight.slg` come from the model |
| All the digits | `drone/log.slg` prints each `Float` whole. Never round there: equal lines mean equal bits |
| One flight, one hash | `flight.sha256` is the log of README.md's flight, `flight.svg` its picture. After a change of the physics, the pilot or the log: `bin/flight write`, and the hash in README.md |
| `libs/` is not this folder's | what `control` and `science` lack is mended there |

`bin/check` is the gate (`spec`, `planted`, `apps` or all of it), `bin/check --help` in the root lists the repository's.

# consensus POC

Raft in spec-lang, checked by the paper's own guarantees, printed by `spec-lang build` into `gen/<backend>/`.

| Rule | Means |
|---|---|
| `src/raft/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| The paper wins | every rule names its section in `@why`; what differs from the paper stands in the README, What is left out |
| Figure 3 stays word for word | a law of `laws.slg` is never weakened to pass |
| A mistake is one line | `mistakes/table.json`: file, from, to, and in `checks` what sees it, which `bin/check planted` asks. One that breaks a guarantee of the paper names its `law`, and `mistakes/<name>.txt` is a history that shows it. A change of `src/` that moves the line moves it there too |
| A move is a value | whatever can happen to servers is a variant of `Move`, never a rule of its own: histories are lists of them |
| The shell decides nothing | `scripts/` carries lines, counts turns and draws what the printed program computed. No rule of Raft is written there |
| `vectors/` come from outside | an answer there is worked out from the paper, never copied from a program |

`bin/check` is the gate (`spec`, `planted`, `apps` or all of it). `bin/consensus` runs it, shows a history, writes the page.

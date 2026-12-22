# consensus POC

Raft in spec-lang, checked by the paper's own guarantees, printed by `spec-lang build` into `gen/<backend>/`.

| Rule | Means |
|---|---|
| `src/raft/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| The paper wins | every rule names its section in `@why`; what differs from the paper stands in the README, What is left out |
| Figure 3 stays word for word | a law of `laws.slg` is never weakened to pass |
| A mistake is one line | `mistakes/table.json`: file, from, to, and the law it breaks. A change of `src/` that moves the line moves it there too |
| A move is a value | whatever can happen to servers is a variant of `Move`, never a rule of its own: histories are lists of them |

`bin/check` is the gate (`spec`, `apps` or both).

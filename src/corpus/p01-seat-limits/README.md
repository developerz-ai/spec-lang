# p01-seat-limits

The program of [01](../../../docs/pocs/01-seat-limits/program.md) in three modules, on every side: `spec-lang test src/corpus/p01-seat-limits --deny warnings`, 10 checks (2 laws, 8 scenarios), all pass.

| File | Holds |
|---|---|
| `seats.slg` | types, the two states, the four rules, the named start world `one_owner` |
| `laws.slg` | `never_over`, `always_owned` |
| `scenarios.slg` | the seven scenarios that start from `one_owner` |

## Beside the design

- Rules are named `seats.add` from the other modules and are `pub`, each with its `@why`.
- `always_owned` traces `add | remove | promote`, not `set_limit`: the lint `W-LINT-LAW-INERT` says that `set_limit` writes none of `seats`.
- Two scenarios more: that every rule asks for an owner, and what each says of somebody who sits already or not at all.

## Limits

- Nothing here exposes a rule, so no run says who can call in.
- `spec-lang test --mutate`, seed 0: all 48 changes are noticed. That a rule counts the owners of its own organisation alone is noticed by `always_owned` alone, in a drawn world: no scenario has two organisations.

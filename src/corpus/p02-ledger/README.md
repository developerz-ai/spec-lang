# p02-ledger

Port of `docs/pocs/02-ledger/program.md`. `spec-lang test src/corpus/p02-ledger --deny warnings`: 9 checks (4 laws, 4 scenarios, 1 property), all pass.

| File | Holds |
|---|---|
| `ledger.slg` | the whole module: the design's `transfer`, and `open`, which the design has no rule for |

## Cuts

| Form in the design | The engine says | The port |
|---|---|---|
| `Id[Account]`, `Id[Request]` | `E-UNSUPPORTED` unsupported: the type `Id[Account]`; `E-NAME-UNKNOWN` no `Request` in scope | `type AccountId = 1..=4;`, `type RequestId = 1..=9;` |
| `Id(1)`, `Id(9)` | `E-NAME-UNKNOWN` no `Id` in scope | literals; the unknown account in `refusals` is `4` |
| `@idempotent(request)` | `E-UNSUPPORTED` unsupported: the note `@idempotent` on a `rule` | dropped. `request` is still stored in each `Entry`, and a request sent twice moves money twice |
| test `sent_again` (replay, then `-> fail KeyReused`) | rests on `@idempotent` | dropped |
| `@given(accounts[left] -> Account(100), ...)` | `E-UNSUPPORTED` unsupported: the `@given` item `accounts[left] -> Account(100)` | whole places: `accounts -> Map(left -> Account(100), right -> Account(5))` |

## Other differences

- `history_explains` quantifies inside the law (`s.accounts.keys.all(x => ...)`) and has no parameter `x`. As written in the design it fails at once: see Findings.
- `moves` also asserts the history entry, because no law caught a wrong one (Limits).
- `@why` added to the two laws and reworded on `transfer`, whose design reason was about `@idempotent`.

- `open` is added: the one rule that writes `accounts` and `opening` together. Without it no rule makes an account, and `history_explains` must say `x in s.opening implies ..`, which is true of an account whose opening balance nobody wrote.
- Two laws are added, which `history_explains` rests on: `opened_is_written_down` (accounts and opening balances have the same keys) and `history_is_of_open_accounts`.

## Findings

- The design asks the engine to "say that such a start exists and show one". It does neither; the evidence line says only how many traces started from lawful worlds.

## Limits

- A random world where an account, its opening balance and a non-empty history agree is rare: a drawn start mostly has no history, and one grows along the trace.
- Mutants caught by `history_explains`: the wrong `to` in the history, `open` without its guard, `open` that writes no opening balance. Without the `Insufficient` guard the claim on `Cents` stops every law with `E-CLAIM`.
- Mutants were run once, by hand, with seed 0.

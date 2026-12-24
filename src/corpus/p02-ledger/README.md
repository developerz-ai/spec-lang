# p02-ledger

The program of [02](../../../docs/pocs/02-ledger/program.md), and a rule that opens accounts, on every side: `spec-lang test src/corpus/p02-ledger --deny warnings`, 10 checks (4 laws, 5 scenarios, 1 property), all pass.

## Beside the design

- `open` is added: the one rule that writes `accounts` and `opening` together. Without it no rule makes an account, and `history_explains` must say `x in s.opening implies ..`, which is true of an account whose opening balance nobody wrote.
- `history_explains` asks of every account inside the law, `s.accounts.keys.all(x => ...)`, and has no parameter `x`.
- Two laws are added, which it rests on: `opened_is_written_down` (accounts and opening balances have the same keys) and `history_is_of_open_accounts`.
- `moves` also asserts the history entry.

## Limits

- A drawn world in which an account, its opening balance and a history agree is rare: most begin without a history, and one grows along the trace.
- `spec-lang test --mutate`, seed 0: of 32 changes 28 are noticed. The four that are not leave `from in accounts` out or put two guards in another order, which only changes the name of the refusal where both refuse.

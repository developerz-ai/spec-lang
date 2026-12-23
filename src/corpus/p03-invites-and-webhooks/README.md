# p03-invites-and-webhooks

Port of `docs/pocs/03-invites-and-webhooks/program.md` (invites only, as the design says). `spec-lang test src/corpus/p03-invites-and-webhooks --deny warnings`: 10 checks (2 laws, 8 scenarios), all pass.

| File | Holds |
|---|---|
| `invites.slg` | the whole module |

## Cuts

| Form in the design | The engine says | The port |
|---|---|---|
| `Id[Invite]`, `Id[User]`, `Id(1)` | `E-UNSUPPORTED` unsupported: the type `Id[Invite]`; `E-NAME-UNKNOWN` no `Id` in scope | `type InviteId = 1..=4;`, `type UserId = 1..=4;`, literals |
| `event accepted(..)`, `accepted.emit(id, user: by)` | runs; `W-LINT-UNUSED-DECL`: nothing in the design listens to it | dropped |
| `@secret token: Token` on a rule parameter | `E-UNSUPPORTED` unsupported: notes on parameters | the parameter without its label |
| `@pii email`, `@secret token` on the fields of `Invite` | `E-UNSUPPORTED` unsupported: notes on fields | the fields without their labels: nothing here keeps an address or a token out of an output |
| `random.token()` | `E-NAME-UNKNOWN` no `random` in scope | **a model**: `resend` takes the new token as an argument, `fresh: Text` |
| `@given(invites[i1] -> Invite(...))` | `E-UNSUPPORTED` unsupported: the `@given` item `invites[i1] -> ...` | `invites -> Map(i1 -> Invite(...))` |

## Other differences

- `member_means_accepted` quantifies inside (`s.members.keys.all(i => ...)`): with the parameter `i: Id[Invite]` it fails at a start world the engine calls lawful (the finding in `../p02-ledger/README.md`).
- A rule added, `invite`, with its test: no rule of the design makes an invite, so only a drawn start world has one that is pending, its week is soon over, and in most runs no call of one of the rules was ever accepted (`E-VACUOUS`).
- One test added, `a_missing_invite_is_gone_to_an_admin`: `invites[id]` fails inside the guard's condition, so the reply is that guard's `Gone`.
- `@why` written for `revoke` and the two laws.

## Findings

- The laws write their rule set inside `Trace[...]`; `type Change = accept | revoke | resend;` is one too, also in the module that declares those rules.

## Limits

- A token passed as an argument is not a random token: nothing here says it is unguessable or fresh.
- `spec-lang test --mutate`, seed 0: of 42 changes 30 are noticed, 9 are no program, and 3 change nothing: `by: admin` on two edges, which `@access` says already, and `id in invites`, without which the clause fails and says no.

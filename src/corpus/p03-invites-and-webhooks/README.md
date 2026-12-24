# p03-invites-and-webhooks

The program of [03](../../../docs/pocs/03-invites-and-webhooks/program.md) (invites only, as the design says), and a rule that makes invites, on every side: `spec-lang test src/corpus/p03-invites-and-webhooks --deny warnings`, 10 checks (2 laws, 8 scenarios), all pass.

## Beside the design

- A rule added, `invite`, with its test: no rule of the design makes an invite, so only a drawn world has one that is pending.
- `member_means_accepted` begins where an invite waits (`@given(invited)`): a drawn token seldom is the one of an invite, and in most drawn worlds no call of `accept` went through (`E-VACUOUS`).
- One test added, `a_missing_invite_is_gone_to_an_admin`: `invites[id]` fails inside the guard's condition, so the reply is that guard's `Gone`.
- The event is `pub`, for nothing here listens to it.

## Limits

- That a token cannot be guessed is no claim of the program, and nothing here tries.
- `spec-lang test --mutate`, seed 0: of 43 changes 30 are noticed, 9 are no program, and 4 are not noticed: `by: admin` on two edges, which `@access` says already; `id in invites`, without which the clause fails and says no; and the event of `accept`, which no test reads.

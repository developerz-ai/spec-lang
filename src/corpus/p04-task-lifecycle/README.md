# p04-task-lifecycle

The program of [04](../../../docs/pocs/04-task-lifecycle/program.md), and a rule that makes tasks, on every side: `spec-lang test src/corpus/p04-task-lifecycle --deny warnings`, 12 checks (5 laws, 7 scenarios), all pass.

## Beside the design

- `add` is added: without a rule that makes a task, a trace that begins with nothing is refusals only.
- `held`, `overdue` and `within_lease` name what the guards, the timer and the laws ask of a `Life`.
- A law added, `expire_frees_the_overdue`: after a step of `expire` no lease is over.
- Tests added: `a_task_is_added_once`, `an_unknown_task_is_not_queued`, and the exact value that a claim stores in `two_waiting`.
- `mistakes/table.json`: the mistakes of the page, each with the checks that see it. The gate plants them.

## Limits

- `a_dead_worker_lets_go` is asked in worlds and traces that are drawn. That nobody waits longer than a lease and a second in every one is not proven.
- `spec-lang test --mutate`, seed 0: of 53 changes 46 are noticed and 5 are no program. The two that are not put two guards of `claim` in another order, which only changes the name of the refusal where both refuse.

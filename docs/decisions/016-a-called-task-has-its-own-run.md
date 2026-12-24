# 016 A called task has its own run

**Status:** accepted, 2026-12-23. The engine and the LIR do it. A printer that has not learned it refuses such a call by name (`E-UNSUPPORTED`).

**Decision.** `@idempotent`, `@retry`, and a `@within` that ends the task are promises of the task that carries them. They hold whoever calls it: a trigger, a rule that starts it, a test, or another task.

```slg
state charged: Set[Int];
state sent: Set[Int];

rule record(order: Int) = { charged.insert(order); }
rule note(order: Int) = { sent.insert(order); }

@idempotent(order)
@retry(5, backoff: 2s)
task charge(order: Int) = { record(order); }

task deliver(order: Int) = {
  charge(order);
  note(order);
}
```

| Question | Answer |
|---|---|
| what the call in `deliver` is | one step. It starts a run of `charge`, or joins the one that has its key, or gets the reply that was kept |
| what `deliver` does then | it waits. The end of that run, a value or a failure, is written into its journal as what the step gave |
| what it sees of the tries | nothing. `run.attempt`, the backoff, the budget, `exhausted:` and the line in `tasks.dead` belong to `charge` |
| after a crash | it waits on: the journal says for which run. It does not call again |
| a task without such a promise | is no run: its steps are steps of the caller |
| `race(charge(1), timeout(5s))` | gives `Timeout` after 5 s, and the run of `charge` goes on by itself |
| a test calls a key whose run waits for its next try | the call joins that run. Time passes, with all that falls due, until the run has ended, and how it ended is the reply |
| a task that waits for itself, or two for each other | `E-DECL-CYCLE` at the call, where the text shows that the key comes back unchanged. Where only a run finds it, `F-BLOCKED` |

**Why.** Somebody who writes `@idempotent(order)` on `charge` means once for each order, and not "unless a task calls it". The backoff is a promise too, to whoever is outside: five tries two seconds apart are what the provider agreed to, so a second caller must not cut the wait short.

**Rejected.** *The steps of a called task are always the caller's*: its key and its tries would be dropped without a word, or the call refused, as it was until today; then every author writes `start` and a second task that listens for the end. *A call wakes the run that sleeps*: it breaks the backoff for everybody. *A call fails with `Busy` while the run sleeps*: each caller would write its own loop around it, which is what `@retry` is there for. *The caller's journal copies the steps*: two runs under one key would each have done half.

**Cost accepted.** A task may now wait for hours, for a run whose tries it does not see. `@within` on the caller is asked before its next step, so it does not end the wait; a `race` with a `timeout` does. A test that calls a task may move the clock.

**Revisit when** a program needs to give up on a run that it called, and not only to stop waiting for it.

**Not claimed.** That every circle is found in the text: one through a key that is computed is found by a run, or by none. That a backend keeps a caller waiting for less than a run of its own costs.

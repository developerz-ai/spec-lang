# 04 Program

> **Design.** It runs as it stands here, and with a little beside it in every backend: [the corpus](../../../src/corpus/p04-task-lifecycle/README.md). The whole module.

```slg
type Life = Queued | Running(box: Id[Box], until: Time) | Done | Failed;
type Task(life: Life = Queued, tries: 0..=3 = 0);

state tasks: Map[Id[Task], Task];
const LEASE: Time = 5min;

fn busy(box: Id[Box]) -> Bool =
  tasks.values.any(it.life.is(Running(box, _)));

@uses(tasks[id].write, clock.read)
@guard(tasks[id].life == Queued else NotQueued)
@guard(not busy(box) else Busy)
@guard(tasks[id].tries < 3 else Spent)
rule claim(id: Id[Task], box: Id[Box]) = {
  tasks[id].tries = tasks[id].tries + 1;
  tasks[id].life = Running(box, until: now() + LEASE);
}

@uses(tasks[id].write, clock.read)
@guard(tasks[id].life.is(Running(box, until)) and now() < until else NotYours)
rule beat(id: Id[Task], box: Id[Box]) = {
  tasks[id].life = Running(box, until: now() + LEASE);
}

@why("work that outlived its lease may already be someone else's")
@uses(tasks[id].write, clock.read)
@guard(tasks[id].life.is(Running(box, until)) and now() < until else NotYours)
rule finish(id: Id[Task], box: Id[Box]) = {
  tasks[id].life = Done;
}

@on(every(1s))
@uses(tasks.write, clock.read)
rule expire() = {
  for e in tasks.entries {
    if e.value.life.is(Running(_, until)) and now() >= until {
      tasks[e.key].life = if e.value.tries < 3 then Queued else Failed;
    }
  }
}

law one_live_task_per_box(t: Trace[claim | beat | finish | expire | crash], b: Id[Box]) =
  t.states.all(s => s.tasks.values.filter(it.life.is(Running(b, _))).size <= 1);

law ended_holds_nothing(t: Trace[claim | beat | finish | expire | crash], i: Id[Task]) =
  t.steps.all(s => i in s.before.tasks and s.before.tasks[i].life in [Done, Failed] implies
    s.after.tasks[i].life == s.before.tasks[i].life);

@why("a claim or a beat holds a task for one lease, and no longer")
law no_lease_is_longer(t: Trace[claim | beat | finish | expire]) =
  t.states.all(s => s.tasks.values.all(v => v.life.is(Running(_, until)) implies until <= s.at + LEASE));

law a_dead_worker_lets_go(t: Trace[claim | expire], i: Id[Task]) =
  t.states.all(s => i in s.tasks and s.tasks[i].life.is(Running(_, until)) implies
    t.within(LEASE + 1s, not it.tasks[i].life.is(Running(_, until))));

const t1: Id[Task] = Id(1);
const t2: Id[Task] = Id(2);
const b1: Id[Box] = Id(1);
const b2: Id[Box] = Id(2);

@given(clock.at(0s), tasks[t1] -> Task(), tasks[t2] -> Task())
test two_waiting = {
  claim(t1, box: b1);
  claim(t1, box: b2) -> fail NotQueued;
  claim(t2, box: b1) -> fail Busy;
}

@given(two_waiting)
test a_silent_worker_loses_it = {
  clock.advance(5min);
  finish(t1, box: b1) -> fail NotYours;
  assert tasks[t1].life == Queued;
  claim(t2, box: b1);
}

@why("`expire` comes once a second, so a lease may be over before it has run")
@given(clock.at(0s), tasks[t1] -> Task(Running(b1, until: 0s), tries: 1))
test a_late_worker_is_refused = {
  beat(t1, box: b1) -> fail NotYours;
  finish(t1, box: b1) -> fail NotYours;
}

@given(two_waiting)
test beats_keep_it = {
  for i in 1..=3 {
    clock.advance(4min);
    beat(t1, box: b1);
  }
  finish(t1, box: b1);
  assert tasks[t1].life == Done;
}

@given(clock.at(0s), tasks[t1] -> Task())
test three_silent_workers_end_it = {
  for i in 1..=3 {
    claim(t1, box: b1);
    clock.advance(5min);
  }
  assert tasks[t1].life == Failed;
  claim(t1, box: b1) -> fail NotQueued;
}
```

`a_dead_worker_lets_go` is the hardest law to state, and by itself it is false from an allowed start: nothing said that no lease ends years ahead. The engine showed that world, `Running(Id(9), until: 1d)` with a lease of five minutes, and asked for the state law that is missing. `no_lease_is_longer` is that law.

The four mistakes of the [README](README.md#done-when) and three more. The gate plants them in the program of [the corpus](../../../src/corpus/p04-task-lifecycle/README.md), one at a time, and is red when a check in the second column is green (seed 0, 200 traces a law):

| Mistake | Red |
|---|---|
| `expire` without its timer | `a_silent_worker_loses_it`, `three_silent_workers_end_it`, `a_dead_worker_lets_go` |
| `now() > until` in `expire` | the same two tests, no law |
| `claim` of a busy box | `two_waiting`, `one_live_task_per_box` |
| `claim` with a lease one minute longer | `no_lease_is_longer`, in the corpus `lease_is_bounded`, and `a_dead_worker_lets_go` |
| `finish`, or `beat`, after the lease has run out | `a_late_worker_is_refused`, written for it: no check had noticed |
| `claim` of a task that has ended | `two_waiting`, `three_silent_workers_end_it`, `ended_holds_nothing` |
| `expire` frees one lease and stops | in the corpus `expire_frees_the_overdue` |

## Limits

- What a law says here is sampled. That `one_live_task_per_box` sees a second task in a box was measured, on each of 20 seeds with 200 traces (2026-12-25); of the next mistake nobody knows it.
- `crash` ends no worker here: a dead one is a worker that no longer calls.

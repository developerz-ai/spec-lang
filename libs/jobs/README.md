# `jobs`

When a rule or a task is due by a calendar. `task`, `every(d)`, `@retry` and `@idempotent` belong to every program; `use jobs;` adds two triggers:

```slg
use jobs;

state swept: List[Time];

@on(daily(at: 3h, zone: "+02:00"))
rule sweep() = {
  swept.push(now());
}

@on(cron("0 9 * * 1-5"))
rule open_up() = {
  swept.push(now());
}

test the_first_night = {
  clock.advance(2h);
  assert swept == [1h];
}
```

| Trigger | Is due |
|---|---|
| `daily(at: 3h, zone: "UTC")` | once a day, at that time of the day |
| `cron("*/15 9-17 * * 1-5", zone: "UTC")` | at each minute its five fields name: minute, hour, day of the month, month, day of the week |

The time 0 is 1970-01-01 00:00 UTC, a Thursday, so a test that says `clock.advance(7d)` knows its days. A rule sees the time it was due, however far the clock moved at once, and no due time comes twice.

## The run that asks

The body of a task may ask of its own run, and nothing else has one:

| | Is |
|---|---|
| `run.attempt` | how often its key was tried, from 1: tries, starts and the calls of a test alike |
| `run.due` | when it was started; for a timer, when it fell due |
| `run.key` | what it is called by, as in `tasks.dead`: its `@idempotent` key, with the labels of that, or `#n` by the number of its start |

They are the same for as long as an attempt lasts. A task that a task calls is a part of that run and asks of it. `@idempotent(run.due)` makes one run for each time a task is due, whoever starts it; `run.attempt` and `run.key` cannot stand there, since the key says whether there is a run.

## A line of cron

`*`, `7`, `1-5`, `*/15`, `10-30/10`, and lists of these; 0 and 7 are both Sunday. When the day of the month and the day of the week are both limited, either one is enough. A line is refused where it is written when it cannot be read, or names a minute that never comes, as `0 0 31 2 *`. So is `9/2`, which some programs read as "9 alone" and others as "every second one from 9 on".

The [suite](tests/calendar.slg) holds the calendar to rows written by a program that walks Python's `datetime`.

## Limits

- A zone is UTC or a fixed distance from it. `Europe/Paris` is refused: a summer needs a table that is not here.
- The names of months and days, `@daily` and `L` are not read.
- A weekly trigger is a line of cron: `cron("0 9 * * 1")`.
- What is due while an app is down is made good by the next start of a `cli` app, one run per due time ([what waits](../cli/real/README.md#what-waits)). TypeScript does it; the other languages refuse such an app.
- `@retain` and the limits on runs of [29](../../docs/idea/29-first-vocabularies.md#jobs) are not here.
- `run.*` runs in the engine and in TypeScript, Ruby and C++; Rust refuses it.

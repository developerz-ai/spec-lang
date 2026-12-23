# `control`

A controller, and the run of a plant under it. `use control;` gives one kind, its note and a function:

```slg
use control;

type Heat = On | Off;
type Room(temp: Float[K], heat: Heat = Off);

@period(1min)
controller Keep(temp: Float[K], was: Heat = Off) -> (Heat, Heat) = {
  let heat = if temp <= 292K then On else if temp >= 294K then Off else was;
  return (heat, heat);
}

law stays_warm(start: 292K..=294K) =
  control
    .simulate(
      Room(start),
      memory: Off,
      control: (room, was) => Keep(room.temp, was: was),
      act: (room, heat) => room.with(heat: heat),
      moved: (room, at, dt) =>
        room.with(temp: room.temp + (if at.heat == On then 0.01[K/s] else -0.01[K/s]) * dt),
      every: Keep.period,
      span: 2h,
    )
    .all(it.plant.temp >= 291K);
```

| Part | Is |
|---|---|
| `Keep(temp, was: ..)` | the controller, a function: what is measured and what it remembers in, what it does and what it remembers next out |
| `Keep.sample(..)` | the rule that an app names, `rules: [Keep.sample]`, and a platform calls once a period. Only a controller without memory has one |
| `Keep.period` | the time of its `@period`, written once for the body, the run and the platform |
| `control.simulate(..)` | a list of `control.Sample(at, plant)`, from `0s` to the last whole period in `span` |

At each sample the controller is asked once, `act` puts its answer on the plant, and the plant moves for one period under it, by one step of [`science.rk4`](../science/README.md). `moved` is the function that `rk4` takes. A controller that remembers nothing gives its answer alone, and `control:` gives `(answer, ())`.

**What it remembers is a value**, a field with a default: what it begins with. A law can run a controller from any memory, as often as it likes, and nothing is left over from one run to the next. A `state` or a `mut` parameter would need a rule to run it, and no law calls a rule.

## How it is known

`spec-lang test libs/control/tests`, and [`src/corpus/vocab-control`](../../src/corpus/vocab-control/runs.slg), the PID controller of [24](../../docs/idea/24-examples.md#pid-controller):

- A tank whose controller lets in a share of what is missing: what is missing shrinks by `1 - share` at each sample, exactly.
- A heater leaves its two temperatures by no more than the room does in one period.
- The motor's speed after 1 to 50 samples, against a model outside the toolchain whose motor moves by the exact exponential.

A memory that is lost, a controller that sees the plant a period late or whose answer comes a period late, a sample too many and a wrong time of a sample are each found by at least one of them.

## Limits

- No app can name a controller that remembers: that takes a rule which keeps the memory between two samples, and a template cannot leave a field of a use out of the parameters of a part.
- No platform calls `sample`: there is no runtime for any.
- One step of `rk4` a period. A plant that is quick beside its period, `dt / tau` near 1 and above, wants a shorter period or an integrator of its own.
- `@period(0s)` is refused where a run takes it, not where it is written: the claims of a note's arguments are not checked.
- What is measured is exact and at once: no noise, no delay, no rounding of a sensor. A program puts them into `control:`.

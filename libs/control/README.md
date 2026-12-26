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
      slope: room => if room.heat == On then 0.01[K/s] else -0.01[K/s],
      along: (room, d, dt) => room.with(temp: room.temp + d * dt),
      every: Keep.period,
      span: 2h,
    )
    .all(it.plant.temp >= 291K);
```

| Part | Is |
|---|---|
| `Keep(temp, was: ..)` | the controller, a function: what is measured and what it remembers in, what it does and what it remembers next out |
| `Keep.sample(temp)` | the rule that an app names, `rules: [Keep.sample]`, and a platform calls once a period with what is measured. What the controller remembers is kept between two samples and begins with its default; the answer is that of `Keep(..)` |
| `Keep.period` | the time of its `@period`, written once for the body, the run and the platform |
| `control.simulate(..)` | a list of `control.Sample(at, plant)`, from `0s` to the last whole period in `span` |

At each sample the controller is asked once, `act` puts its answer on the plant, and the plant moves for one period under it, by one step of [`science.rk4`](../science/README.md). `slope` and `along` are the functions that `rk4` takes. A controller that remembers nothing gives its answer alone, and `control:` gives `(answer, ())`.

**What it remembers is a value**, a field with a default: what it begins with. A law can run a controller from any memory, as often as it likes, and nothing is left over from one run to the next. Only `Keep.sample` has a state, and a property holds it to `Keep(..)`, sample by sample. At most one field has a default, and the answer is a pair: what it does, and that field for the next sample. A controller without a `@period` is refused where it is written.

## How it is known

`spec-lang test libs/control/tests`, and [`src/corpus/vocab-control`](../../src/corpus/vocab-control/runs.slg), the PID controller of [24](../../docs/idea/24-examples.md#pid-controller):

- A tank whose controller lets in a share of what is missing: what is missing shrinks by `1 - share` at each sample, exactly.
- A heater leaves its two temperatures by no more than the room does in one period.
- The motor's speed after 1 to 50 samples, against a model outside the toolchain whose motor moves by the exact exponential.
- `Keep.sample`, asked with a list of temperatures, against `Keep(..)` that is given its memory each time.

A memory that is lost, a controller that sees the plant a period late or whose answer comes a period late, a sample too many, a wrong time of a sample and a `sample` that keeps nothing are each found by at least one of them.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- No platform calls `sample`: there is no runtime for any. A controller has one memory in a program, so two motors under one controller want a `Map` of memories and a rule of their own.
- One step of `rk4` a period. A plant that is quick beside its period, `dt / tau` near 1 and above, wants a shorter period or an integrator of its own.
- What is measured is exact and at once: no noise, no delay, no rounding of a sensor. A program puts them into `control:`.

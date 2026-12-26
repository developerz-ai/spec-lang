# `science`

What moves by a law of motion, and the two waves it takes. `use science;` gives `science.solve(...)`, or each by its name, `use science.solve;`. It brings no words, so it is a [`contract.slg`](contract.slg) alone.

| Function | Gives |
|---|---|
| `solve(from, method:, step:, span:)` | the states of a run: the first, then one after each whole `step` in `span`. A `step` below zero goes back in time |
| `verlet(s, kick:, drift:, dt:)` | `s` after one step of the method of Störmer and Verlet, which keeps energy near what it was however long the run |
| `rk4(s, slope:, along:, dt:)` | `s` after one step of the classical method of Runge and Kutta: four slopes, a far smaller error at each step, and energy that slowly goes away |
| `sin(x)` `cos(x)` | of an angle, `Float[rad]`; no number for one without an end |

A program says how its state moves in functions of its own units, each over a time `dt` in seconds. For `verlet` they are two: `kick` changes the speeds by the forces where things are, `drift` the places by the speeds.

```slg
use science;

type Spring(x: Float[m], v: Float[m/s] = 0[m/s], k: Float[1/s²] = 4[1/s²]);

fn swung(s: Spring, dt: Time) -> Spring = science.verlet(
  s,
  kick: (a, d) => a.with(v: a.v - a.k * a.x * d),
  drift: (a, d) => a.with(x: a.x + a.v * d),
  dt: dt,
);

law it_stays_within(x: 0.1m..=1m) =
  science
    .solve(Spring(x), method: (s, dt) => swung(s, dt: dt), step: 10ms, span: 5s)
    .all(it.x.abs() <= x * 100.1%);
```

For `rk4` they are `slope`, how fast `s` changes, and `along`, `s` a time further along a slope. What a slope is, the program says: a quantity where one thing moves, a tuple or a record where more do. So `w' = (k - w) / tau` is:

```slg
use science;

type Motor(w: Float[rad/s] = 0[rad/s], k: Float[rad/s] = 300[rad/s], tau: Time = 50ms);

test one_step_up = {
  let next = science.rk4(
    Motor(),
    slope: m => (m.k - m.w) / m.tau,
    along: (m, d, dt) => m.with(w: m.w + d * dt),
    dt: 10ms,
  );
  assert next.w in 54.38[rad/s] ± 0.01%;
}
```

The units of a slope are checked where it is used, and a field that does not move, `k`, keeps its claims. The slope is asked four times in a step, `along` seven times.

## How it is known

`spec-lang test libs/science/tests`, and [`src/corpus/vocab-science`](../../src/corpus/vocab-science/pendulum.slg), a pendulum:

- One step of `rk4` changes the energy of a frictionless swing by the factor `1 - z^6/72 + z^8/576` for a step of `z` radians. A law holds each step to it within 1e-12.
- Ten steps of `y' = 1 / (3x - 2y + 1)` give the table another program printed ([Mathematica tutorial, Brown University](https://www.cfm.brown.edu/people/dobrush/am33/Mathematica/ch3/RK4.html)), to its six digits.
- `verlet` keeps `x^2 (1 - z^2/4) + v^2` of a swing, and a step back leads to where it came from: both laws.
- A pendulum let go at 0.1 to 2.5 radians takes the time that the arithmetic-geometric mean gives for it.
- `sin` and `cos` are the Taylor series in ordinary arithmetic, so every backend gives the same bits. The suite has 14 arguments up to a million radians with the values that exact fractions give, each met within 2e-16. The same algorithm in Python doubles, at 3,000 random arguments up to a million, was off by at most 1.8e-16.

Fifteen mistakes, in the slopes, the weights, the order of a kick and a drift, the count of steps, a term and a sign of a wave, stand in [`mistakes/table.json`](mistakes/table.json) with the checks that see each. The gate plants them one at a time, and is red when a check misses one.

## Limits

- The step is the program's to choose, and nothing says that it is too long: the error of `rk4` at one step grows with `dt^5`, that of `verlet` with `dt^3`. Half the step and compare.
- `verlet` is for motion whose forces do not depend on speed: no friction, no magnet.
- Past a million radians `sin` and `cos` lose digits, since a turn is then no longer taken off exactly.
- Every state of a run is kept. A long run in small steps takes memory for each.
- A run is as long as its steps: on the engine one of the pendulum took 0.16 ms of a core (100 runs of 1,000 steps, 16 s), so a law over long runs is slow.

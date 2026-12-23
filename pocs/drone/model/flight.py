"""The same flight by another program: the equations of motion, the pilot and the wind as README.md describes them,
in plain Python floats, written without a look at what spec-lang makes of its source.

    python3 model/flight.py "0,10 20,10 20,20 0,12" [seed] [steps]
    python3 model/flight.py "0,10 20,10 20,20 0,12" 7 40 --against drone.log

The first prints a line for each tenth of a second: time, metres along and up, lean, newtons of both motors, wind along
and up. The motion between two samples is solved in `steps` steps of the classical Runge-Kutta method, 40 where nothing
is said; the program takes one. The second says how far apart the log of a program and this flight are at most.
"""

import argparse
import sys
from math import ceil, cos, hypot, sin

G, MASS, ARM, INERTIA = 9.81, 0.5, 0.12, 0.004
MOST, LAG, DRAG, PERIOD = 5.0, 0.04, 0.2, 0.02
FAST, CLIMB, LEAN = 6.0, 3.0, 0.35
LOWEST, HIGHEST, NEAR = 2.0, 118.0, 0.5
# How far a program that takes one step for forty may be from here, in metres.
ALLOWED = 0.000011


def clamp(v, low, high):
    return max(low, min(high, v))


def slope(state, ask, wind):
    _, _, lean, vx, vz, turn, front, rear = state
    lift = front + rear
    return (
        vx,
        vz,
        turn,
        (lift * sin(lean) - DRAG * (vx - wind[0])) / MASS,
        (lift * cos(lean) - DRAG * (vz - wind[1])) / MASS - G,
        (rear - front) * ARM / INERTIA,
        (ask[0] - front) / LAG,
        (ask[1] - rear) / LAG,
    )


def moved(state, ask, wind, steps):
    h = PERIOD / steps

    def on(d, dt):
        return [a + dt * b for a, b in zip(state, d)]

    for _ in range(steps):
        a = slope(state, ask, wind)
        b = slope(on(a, h / 2), ask, wind)
        c = slope(on(b, h / 2), ask, wind)
        d = slope(on(c, h), ask, wind)
        state = [s + h / 6 * (p + 2 * q + 2 * r + t) for s, p, q, r, t in zip(state, a, b, c, d)]
    return state


class Pilot:
    def __init__(self, plan):
        self.plan, self.next, self.along, self.up = plan, 0, 0.0, 0.0

    def ask(self, state):
        x, z, lean, vx, vz, turn, _, _ = state
        to = self.plan[self.next]
        if self.next + 1 < len(self.plan) and (to[0] - x) ** 2 + (to[1] - z) ** 2 <= NEAR**2:
            self.next += 1
            to = self.plan[self.next]
        off_x = clamp(1.0 * (to[0] - x), -FAST, FAST) - vx
        off_z = clamp(1.6 * (to[1] - z), -CLIMB, CLIMB) - vz
        wish = (1.8 * off_x + self.along) / G
        want = clamp(wish, -LEAN, LEAN)
        lift = clamp(MASS * (G + 3.2 * off_z + self.up) / cos(lean), 0.5, 2 * MOST)
        twist = INERTIA / ARM * (80 * (want - lean) - 14 * turn)
        front, rear = (lift - twist) / 2, (lift + twist) / 2
        if 0 < front < MOST and 0 < rear < MOST and want == wish:
            self.along += 0.6 * off_x * PERIOD
            self.up += 1.6 * off_z * PERIOD
        return clamp(front, 0, MOST), clamp(rear, 0, MOST)


class Air:
    """Turns to a new strength once a second, a tenth of the way there each period. Without a seed it is still."""

    def __init__(self, seed):
        self.seed, self.left, self.toward, self.now = seed, 0, (0.0, 0.0), (0.0, 0.0)

    def drawn(self):
        self.seed = self.seed * 16807 % 2147483647
        return 2 * self.seed / 2147483647 - 1

    def blown(self):
        if self.left == 0:
            self.left = 50
            if self.seed is not None:
                self.toward = (6 * self.drawn(), 2 * self.drawn())
        self.left -= 1
        self.now = tuple(n + (t - n) * 0.1 for n, t in zip(self.now, self.toward))
        return self.now


def fly(plan, seed=None, steps=40):
    plan = [(x, clamp(z, LOWEST, HIGHEST)) for x, z in plan]
    seconds = sum(4 + ceil(abs(b[0] - a[0]) / 3.5 + abs(b[1] - a[1]) / 2) for a, b in zip(plan, plan[1:]))
    state = [*plan[0], 0.0, 0.0, 0.0, 0.0, MASS * G / 2, MASS * G / 2]
    pilot, air = Pilot(plan), Air(seed)
    yield 0, state, air.now
    for n in range(1, round(seconds / PERIOD) + 1):
        ask = pilot.ask(state)
        state = moved(state, ask, air.blown(), steps)
        yield n, state, air.now


def lines(plan, seed, steps):
    for n, state, wind in fly(plan, seed, steps):
        if n % 5 == 0:
            yield [n / 50, *(state[i] for i in (0, 1, 2, 6, 7)), *wind]


def apart(log, flight):
    """The most metres between the two at one time, or None where they are not the same tenths of a second."""
    if [at[0] for at in log] != [at[0] for at in flight]:
        return None
    return max(hypot(a[1] - b[1], a[2] - b[2]) for a, b in zip(log, flight))


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description="The same flight by another program.")
    ask.add_argument("plan")
    ask.add_argument("seed", nargs="?", type=int)
    ask.add_argument("steps", nargs="?", type=int, default=40)
    ask.add_argument("--against", metavar="LOG")
    args = ask.parse_args()
    points = [tuple(float(v) for v in p.split(",")) for p in args.plan.split()]
    flight = list(lines(points, args.seed, args.steps))
    if not args.against:
        for at in flight:
            print(*(repr(v) for v in at))
        sys.exit()
    with open(args.against) as f:
        far = apart([[float(v) for v in row.split()] for row in f if not row.startswith("#")], flight)
    if far is None or far > ALLOWED:
        sys.exit(f"{args.against} is not this flight: {'other times' if far is None else f'{far} m apart'}")
    print(f"at most {far * 1000:.1g} mm from the flight of model/flight.py, which takes {args.steps} steps a sample")

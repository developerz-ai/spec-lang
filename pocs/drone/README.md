# drone: one flight, four languages, the same bits

A small aircraft that holds a height and flies through given points in a wind: its physics, its controller and its wind are one program in [`src/drone/`](src/drone/). It is written in the units it is about, and `spec-lang test` asks it what an engineer would ask before it may fly.

It is a machine with two motors, seen from the side: it moves along and up, and leans to fly sideways. Fifty times a second the pilot reads the sensors and asks the motors; in between the motion follows Newton's laws.

![Height over 33 s: level at 10 m, up to 20 m, down to 12 m and level again. Under it the wind from below and above; the strongest gust while the machine holds 12 m moves it by at most 8 cm](flight.svg)

The picture is drawn by [`model/picture.py`](model/picture.py) from the log that the program prints.

```bash
bin/check spec                                    # its laws, on the interpreter
spec-lang run src 'fly("0,10 20,10", wind: Some(7))' --in drone.log   # a flight, without building anything
bin/check planted                                 # plants each known mistake and shows what notices
gen/rust/bin/build                                # builds one of the four printed programs: rust, bun, ruby, cpp
bin/drone rust fly "0,10 20,10 20,20 0,12" --wind 7   # flies that plan; the same seed is the same wind
bin/flight                                        # the flight of the picture by all four, the hash of each log and what built it
```

## The same flight

The log of that plan in that wind has a line for each tenth of a second, 331 of them, with every number whole. Its SHA-256 is

```text
f9eab18cf11625278520041b3bfb24e34b76821cc2ab931604bda487cc7f41dc
```

from the interpreter and from each of the four programs, and [`flight.sha256`](flight.sha256) holds it. `bin/drone <language> fly "0,10 20,10 20,20 0,12" --wind 7 | sha256sum` says it for one of them, and `bin/flight` prints beside each hash what compiled the program. First seen with rustc 1.100.1, Bun 1.5.0, Ruby 4.0.10 and GCC 16.0.1.

## The source

```text
src/drone/body.slg     mass, motors and air: how fast each part of the machine changes, and what is known of that in closed form
src/drone/air.slg      the wind, drawn from a seed
src/drone/pilot.slg    the controller, a use of libs/control: where it should be -> how fast -> how much it leans -> the motors
src/drone/world.slg    the machine, the air round it, and which reading gets lost
src/drone/flight.slg   a whole flight: control.simulate over the four above
src/drone/laws.slg     what must hold before it may fly
src/drone/plan.slg     the points as somebody writes them
src/drone/log.slg      a flight as text, every number with all its digits
model/flight.py        the same flight by another program
model/picture.py       the picture above, from a printed log
mistakes/              fourteen known mistakes, each a change of one line
```

What `control` and `science` give is used as it is: `controller` with its `@period`, `simulate`, `rk4`, `sin` and `cos`.

## The machine

| | |
|---|---|
| Mass, arm, moment of inertia | 0.5 kg, 12 cm from the middle to a motor, 0.004 kg m² |
| A motor | 0 to 5 N, reaches 63% of a change in 40 ms. Hovering takes 2.45 N of each |
| Air | drags with 0.2 N for each m/s |
| Wind | up to 6 m/s along and 2 m/s up or down. Once a second it turns to a new strength and goes a tenth of the way there in each period; still without a seed |
| Pilot, every 20 ms | no faster than 6 m/s along and 3 m/s up, leans no more than 0.35 rad, flies between 2 m and 118 m whatever the plan says; a point is reached within 0.5 m |
| How fast it wants to be | 1 m/s for each metre that it is off along, 1.6 m/s for each metre up |
| How it gets there | 1.8 m/s² along and 3.2 m/s² up for each m/s that is missing, and a steady push that grows by 0.6 and 1.6 m/s² in each second of it, but never at a limit |
| How it leans | 80 rad/s² for each radian that is missing, less 14 rad/s² for each rad/s that it turns already. Both motors together push with 0.5 N at least |

The numbers are chosen here, for a machine that could exist. None was measured on one.

## The laws

Each was planted a mistake: [`mistakes/table.json`](mistakes/table.json) has the change, and `bin/check planted`, a part of the gate, makes it and shows who sees it. On seeds 0 to 9 each turned its check red every time. A counterexample is shortened to what is not nothing.

| It must hold | Asked of | Planted mistake | What the toolchain answered |
|---|---|---|---|
| It never touches the ground, whatever the plan says | 100 flights of 1.5 s from 2 to 6 m | the plan is followed however low it leads | `z: 2.0[m], goal: 0.0[m], seed: 1` |
| | | it leans as much as it likes | `z: 2.0[m], vx: -4.0[m/s], goal: 0.0[m], seed: 1` |
| It never flies above 120 m | 100 flights of 1.5 s from 114 to 118 m | the plan is followed however high it leads | `z: 116.8[m], goal: 124.0[m], seed: 126523288` |
| No motor is asked for more than it has | 100 readings, also impossible ones | the limit of one motor is left out | `z: 9.0[m], lean: -1.578[rad], vz: 5.0[m/s]` |
| Nothing builds up while a motor is at its limit | the same | it goes on learning there | all still, and a steady push of 1 m/s² learned before |
| A second of the strongest gust, and two seconds later it is back: 10 cm in height, 50 cm along | 100 gusts, up to 8 m/s along and 4 m/s up or down | it does not look at how fast it climbs already | `along: 0.0[m/s], up: 0.9[m/s]` |
| From rest to a height 2 m off: within 10 cm after a second and a half, never past it by more than a twentieth | up and down | height is corrected at half the speed | `reaches_a_new_height (2m)` fails |
| In the strongest steady wind it stands within 15 cm of its place after 8 s | three winds | it does not learn the wind | `holds_its_place` fails |
| A lost reading is over with its period | 100 memories | without a reading it forgets what it knew | the first memory asked, all nothing |
| One lost reading moves the path by less than 5 cm in a second | 100 pairs of flights | without a reading the motors go back to hovering | `vz: -1.0[m/s], seed: 1, when: 1` |
| Without air its path is the parabola of the schoolbook | 100 throws, to a millionth of a millimetre | the lift does not lean with the machine | `lean: 1.0[rad], push: 1.0, n: 1` |
| Two unequal motors turn it ever faster, with the square of the time | 100 pairs | it turns away from the stronger motor | `front: 0.0, rear: 1.0, n: 1` |
| It falls against the air as the formula says | three times | the air does not hold it back | `falls_against_the_air` fails |
| The wind is that of a published generator | its 10,000th number | one digit of it is wrong | `as_published` fails |

## How it is known

| Against | What agrees | How near |
|---|---|---|
| Closed forms: the parabola, the steady twist, the fall against the air | the physics, alone | 10⁻⁹ m, 10⁻⁹ rad, 10⁻⁷ of the speed |
| [`model/flight.py`](model/flight.py): the description below, written a second time in plain Python, with forty steps where the program takes one | the whole flight of the picture, printed by each program | 0.011 mm, and `bin/flight` asks it |
| The same with one step a sample, as the program | where it is, at each tenth of a second | 10⁻¹³ m |
| Park and Miller, Communications of the ACM 31 (1988): from 1, the 10,000th number is 1043618065 | the wind's generator | the number itself |

## Limits

- **No real motor has turned.** Mass, motors, drag and wind are a model with chosen numbers. A law that holds here says nothing about a machine whose numbers differ, and nothing of what the model leaves out: the ground effect, a battery that gets weaker, a sensor that is wrong and not only silent.
- **A plane, not space.** It moves along and up. Turning about its own axis and flying round a corner are not here.
- **It begins in the air.** Taking off, landing and the ground itself are not in the model; the law says that it never gets there.
- **The laws are `sampled`.** Each is asked of 100 flights of 1 to 3.3 s that start in the middle of one, or of 100 single readings. No proof covers the rest.
- **One lost reading, not many.** Without readings the motors go on as last asked, and nothing brings the machine down safely.
- **Both programs come from one description**, this page, and from one author. The model finds a slip in either program, and no mistake that the description itself makes.
- **The same bits on x86-64 only.** ARM was not tried. Every number is an IEEE 754 double, worked out by adding, multiplying, dividing and rounding, sine and cosine too: no language's own `sin` is asked. A compiler that joins a product and a sum into one step gives another last digit; the printed C++ forbids it to its compiler.

# platformer: one game, four backends, one C library

> **A fixed-tick 3D game in spec-lang.** Skyhop is an original platformer: Pip runs, jumps, rides a moving platform, takes gems, stomps crawlers and reaches a flag. [`src/`](src/) holds the whole game: rules, levels, frame and the raylib edge. `spec-lang build` prints it as Rust, TypeScript on Bun, Ruby and C++ into [`gen/`](gen/); in [`out/`](out/) four model sessions wrote the four by hand, before there was a compiler. Each binds [raylib](https://www.raylib.com) 5.5 (C) through the foreign function interface of its language. The models and the shader come from [ts23d](https://github.com/developerz-ai/ts23d) recipes in [`assets/`](assets/). One suite judges all eight, byte for byte where bytes are fixed and pixel for pixel where they depend on the GPU.

![Pip, a crawler, gems and the flag, as raylib draws them with the lit shader](assets/out/preview-large.png)

## The source

```text
src/
  hop/geom.slg      sub-metres (1/256 m), boxes, overlap and touch: pure integers, no floats
  hop/model.slg     Pad, Player, Solid, Mover, Gem, Crawler, Level
  hop/levels.slg    the meadow and the ridge, on a quarter-metre grid
  hop/physics.slg   one tick of movement: run, jump, coyote time, slide, fall, one-way movers, patrol
  hop/world.slg     the state, two rules, start and step, and what every world they lead to is; named start worlds for tests
  hop/render.slg    the frame as data, and as text
  hop/screen.slg    every raylib call, declared `foreign c`, and the rule that draws a frame
  hop/laws.slg      what holds along any sequence of steps
  hop/tests/        moves, touches, every axis on both sides of a touch, whole winning runs of both levels, raylib against the spec
  apps/{rust,bun,ruby,cpp}.slg   the only files that differ: @target(...)
```

A rule and a pure function, as written (`hop/world.slg`, `hop/physics.slg`):

```slg
@why("a hit or a fall costs a life and sends the hero back to the start; the last one ends the game")
@guard(mode == Playing else Over)
rule lose(why: Text) = {
  out.line("{ticks} {why}");
  lives = lives - 1;
  player = Player(stage.start);
  if lives == 0 {
    mode = Lost;
    out.line("{ticks} lost");
  }
}

@why("a crawler walks to the end of its beat and turns")
@cases(
  Crawler(1, at: Vec3(0, 0, 0), lo: -10, hi: 10, dir: 1, speed: 4) -> Crawler(1, at: Vec3(4, 0, 0), lo: -10, hi: 10, dir: 1, speed: 4),
  Crawler(1, at: Vec3(8, 0, 0), lo: -10, hi: 10, dir: 1, speed: 4) -> Crawler(1, at: Vec3(10, 0, 0), lo: -10, hi: 10, dir: -1, speed: 4),
)
pub fn patrol(c: Crawler) -> Crawler = {
  let x = c.at.x + c.dir * c.speed;
  if x >= c.hi { return c.with(at: c.at.with(x: c.hi), dir: -1); }
  if x <= c.lo { return c.with(at: c.at.with(x: c.lo), dir: 1); }
  return c.with(at: c.at.with(x: x));
}
```

The C library, as written (`hop/screen.slg`), and a law (`hop/world.slg`):

```slg
@uses(screen.write)
rule draw_cube(box: Box, color: Rgb) = foreign c "raylib#DrawCube";

pub fn check_collision_boxes(a: Box, b: Box) -> Bool = foreign c "raylib#CheckCollisionBoxes";

@why("the hero is never inside a solid")
law never_inside_a_solid(t: Trace[start | step | lose]) =
  t.states.all(w => w.stage.solids.all(s => not geom.overlaps(physics.body(w.player.at), b: s.box)));
```

Not written anywhere in `src/`: the window loop, argument parsing, the input script reader, asset loading, struct layouts, the conversion to `float`. The [`game` vocabulary](docs/game-vocabulary.md) derives them; the [contract](docs/contract.md) fixes their bytes.

## What its laws see

`bin/check planted` makes each mistake of [`mistakes/table.json`](mistakes/table.json) in a copy of the program, one at a time, and every check beside it has to turn red. On seeds 0 to 9 the laws did.

| Planted mistake | Seen by |
|---|---|
| a level is played without its movers | `the_stage_is_a_level` |
| a new level keeps the lives that are left | `every_start_is_alike` |
| each tick begins without a gem | `taken_only_grows` |
| who lands has a life more | `lives_never_rise` |
| a game that is won goes on | `over_is_final` |
| a tick counts for two | `one_tick_per_step` |
| a jump is a hundred times as fast | `world.a_fall_ends_near` |
| who is in the air may jump | `world.a_jump_starts_near` |
| a crawler walks to the side | `world.crawlers_keep_their_beat` |
| who lands stands a little too low | `world.never_inside_a_solid` |
| who runs gets faster and faster | `world.speed_is_bounded` |
| the last life goes and the game goes on | `world.lost_means_no_lives` |
| a level begins with a gem that it does not have | `world.taken_are_real_gems` |
| a gem is a life | `touches.a_gem_gives_no_life` |
| a fall gives the gems back | `touches.a_fall_keeps_the_gems` |
| who ran over an edge may jump for ever | `moves.a_jump_counts_for_so_long` |
| the line under the level is twice as deep | `touches.falling_out_costs_a_life`, `touches.the_line_itself_is_no_fall` |
| who runs into a wall stands in it | `axes.a_wall_stops_a_run`, `moves.a_wall_stops_the_body_flush` |
| a crawler goes a step too far before it turns | `physics.patrol` |
| a fall gets faster and faster | `moves.a_fast_fall_lands` |

The last seven are seen by an example and by no law, on none of these seeds: a history of 40 ticks seldom comes to the edge of a level, to a wall or to a gem. `touch_matches_raylib` has no mistake: raylib is asked by the printed programs, and the interpreter leaves that check blocked.

## Results

| | Rust | TypeScript (Bun) | Ruby | C++ |
|---|---|---|---|---|
| Written by hand by | Claude Opus 5.5 | Claude Fable 5.2 | Claude Opus 5.5 | Claude Fable 5.2 |
| Parity cases, by hand and printed | 46/46 and 46/46 | 46/46 and 46/46 | 46/46 and 46/46 | 46/46 and 46/46 |
| Keys pressed in the window, by hand and printed | 15/15 and 15/15 | 15/15 and 15/15 | 15/15 and 15/15 | 15/15 and 15/15 |
| Product / test lines, by hand | 2274 / 1384 | 1534 / 1038 | 1054 / 745 | 2163 / 1672 |
| Lines at the raylib edge, by hand | 599 | 547 | 277 | 288 |
| How it calls C | `extern "C"`, `#[repr(C)]` | `bun:ffi` plus a 22-function C shim | the `ffi` gem | `#include "raylib.h"` |
| Median per command, by hand and printed | 0.8 and 0.9 ms | 3.6 and 5.4 ms | 9.6 and 20.0 ms | 1.1 and 1.1 ms |
| 1,000,000 idle ticks, by hand and printed | 0.04 and 0.10 s | 0.17 and 10.3 s | 15.9 and 39.2 s | 0.02 and 0.40 s |

All eight draw the same picture: the hashes of the pixels of 4 of 4 `shot` cases are alike. A game needs 60 ticks a second, and the slowest printed program does 25,000.

The source has 879 product lines, start worlds included, 74 of them the raylib edge, and 380 test lines. `spec-lang test src --deny warnings`: 130 checks pass and 1 is blocked, `touch_matches_raylib`, which reaches `foreign c` and runs only in a printed program, where all four run it against the real library.

Method: 2026-12-25, a runner of GitHub (`ubuntu-24.04`, software GL under Xvfb) with nothing else on it. Lines from `bun scripts/stats/loc.ts` (non-blank, test by path); edge lines are the non-blank ones under each program's `screen` code, with the shim of Bun. Times per command from `bun scripts/parity/run.ts`: wall time of each process, median of 71 runs. Ticks: `run` on a script of ten lines `100000 -`, median wall time of 3 runs.

What the projections found is in [findings.md](findings.md).

## Run it

```bash
bin/setup                                       # toolchains, raylib 5.5 into vendor/, deps, build all eight
bin/skyhop cpp play                             # arrows or WASD to run, space to jump, Esc to quit
bin/skyhop rust play --level 2
bin/skyhop ruby run < parity/inputs/meadow-win.txt
xvfb-run -a bin/skyhop bun shot --at 150 --out frame.png < parity/inputs/meadow-win.txt
bin/check                                       # the gate: spec, gen/ current, scripts, assets, eight gates, parity, keys
bin/regen                                       # rebuild gen/ from src/ with spec-lang build
```

`bin/setup` builds raylib from source and needs the X11 and GL headers (`libxinerama-dev libxcursor-dev libxrandr-dev libxi-dev libgl-dev`) and `xvfb`; pressing the keys needs `libxtst6`. For agents: [CLAUDE.md](CLAUDE.md) and the `projector` agent.

## Limits

- Models wrote every file under `out/`, and the runtimes in `libs/{game,raylib}/real/` were lifted from them, so generated and hand-written code can share a bug. The contract and the vocabulary card are hand-written. The raylib runtimes load this game's asset layout.
- `play` is opened under a virtual display, where the gate presses its keys; nobody has played it for feel.
- Pixel hashes compare backends on one machine and one driver. They do not say the picture is good; the previews and a person's eyes do.
- Two small levels, one player, no sound. A second game will find what the `game` vocabulary lacks.
- Times are of one machine, and those per command compare start-up more than anything else.

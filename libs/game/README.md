# `game`

A fixed-tick, single-player game with a window. The form is in [`vocab.slg`](vocab.slg); the meaning is the platformer POC's [vocabulary card](../../pocs/platformer/docs/game-vocabulary.md) and [contract](../../pocs/platformer/docs/contract.md).

| Adds | Form | Checked here |
|---|---|---|
| kind | `component Pos(x: Float[m], y: Float[m]);` | `Pos` is the record and its rows, a `Map[Id[Entity], Pos]` |
| kind | `system move(pos: mut Pos, vel: Vel) = { .. }` | each parameter is a component; a `mut` one is changed in its place |
| trigger | `@on(tick(60Hz))` on a rule or a system | a whole number from `1Hz` to `1000Hz` |
| app note | `@bin("skyhop")` | one text |
| app note | `@window(960, 540, "Skyhop")` | width and height from 1 to 16384, a title |
| app shape | `app A(start: .., tick: .., input: .., frame: .., dump: .., report: ..)` | each names a rule or a `fn` as `app Game(...)` says; the rule named by `tick` has `@on(tick(..))` |
| handler `screen` | effect `screen.write` | only `foreign` declarations state it; a `fn` cannot have it |
| handler `keys` | effect `keys.read` | only `foreign` declarations state it |
| handler `out` | offered from `cli` (`use cli.out;`) | as in `cli` |

`contract.slg` is empty: drawing and the keyboard are another library's calls, [`raylib`](../raylib/README.md) among them. `pretend.slg` is empty: a check that reaches `screen` or `keys` reaches a `foreign` body and is blocked.

A thing in the world is an `Id[Entity]`, and what it is made of are the components that have a row for it: `Pos[ball]`, `ball in Vel`, `Pos.values.all(it.y >= 0m)`, and `@given(Pos[ball] -> Pos(0m, y: 10m))` in a test. [`src/corpus/vocab-game-systems`](../../src/corpus/vocab-game-systems/ball.slg) moves some.

`move()` is a rule: it does its body once for each thing that has a row in every one of its components, in the order of their ids. `move.one(mut pos, vel: ..)` is the body for one thing, which a test can call without a world. The order of two systems is that of the rule that calls them. A law over a trace takes a system like any rule, `Trace[move]`.

## Limits

- A system has nothing but components as parameters: the length of a step is a `const`. It cannot ask for things that lack a component.
- A `pub` system lists in `@uses` what it reads and writes, its components too.
- `@post` on a system does not see its parameters: write it as a law over `Trace[..]`.
- `@alloc(none)` on a system is refused (`E-BUDGET`): it makes a list of the ids each time it is called.
- The LIR and the printers refuse a system with a `mut` component (`E-UNSUPPORTED`): it runs in the engine alone.
- One POC wrote it. Sound, several players, menus and saving are not here.
- `1000Hz` and `16384` are bounds chosen here, not measured needs; the platformer uses `60Hz` and `960 x 540`.
- What `play`, `run`, `draw` and `shot` do with the six fields is the runtime's (`real/<lang>/`), not stated here.
- `@bin` is declared here and in `cli` with the same form; a module that uses both cannot write it (`E-NOTE-AMBIG`).

# Findings

## Result

Partly: the rules and their laws are in `src/` and green on `spec-lang test`. The printed programs come next.

## Spec errors

| # | What | Status |
|---|---|---|
| 1 | `it` that stands only inside a text is not seen: `(1..=n).map("{it}")` is `E-NAME-UNKNOWN`. The card knows no such exception | reported; written `n => "{n}"` here |
| 2 | [The status](../../docs/idea/README.md#what-runs) says the core library runs but for three names; `Map.filter` is `E-UNSUPPORTED` as well | reported; written `m.values.filter(..)` here |
| 3 | `own` as a name for a local answers "expected an expression, found `.`", and does not say that `own` is a word of the language | reported |

## Surprises

- **`match` is no expression inside a lambda or an `and`.** It may stand after `=`, `return` and `=>` of an arm, so a lambda that chooses needs a block and a `return`. It cost a rewrite each time.
- **A constant is a seed for the draws.** A position drawn at random is almost never lawful, and `E-GEN` says so. With a constant that lists thirteen lawful positions, drawn values are often one of them, or one with a single thing changed: the same type then draws at once.
- **A walk needs a rule of its own.** Two squares drawn at random are hardly ever a legal move, so `tests/walk.slg` has a rule that draws a number and plays the move at that place among the legal ones.
- **Planting mistakes found two weak laws.** With the pawn taken in passing left on the board, no law was red: "a move takes at most one man" is also true of taking none. The law now says that a move written with an `x` takes one and any other none. And `an_ended_game_takes_no_move` was green without the guard it is there for, because the walk offered an ended game only moves that no position allows.
- **A counterexample corrected a law.** `an_ended_game_takes_no_move` was also false of a new game begun after the end; the toolchain gave that game in two calls.

- **How a check begins is most of what it costs.** The first laws walked up to forty moves from full boards: over 180 s of processor time on every side. They now look one move on from thirteen positions of few men. `no_side_leaves_itself_in_check` went away altogether, because the type of `current` says it.

## Numbers

Method: user CPU seconds of `/usr/bin/time`, two runs, `spec-lang test src --no-cache` on a machine with 8 cores and much other work on it, so these are too high rather than too low.

| What | |
|---|---|
| all 102 checks as they are | 9.05 s, 9.09 s |

## Verdict

Open until the four programs agree with the counts.

## Limits

- One program by one author with the documentation at hand.

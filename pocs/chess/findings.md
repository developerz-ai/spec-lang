# Findings

## Result

**Done.** The rules are in `src/`, green on `spec-lang test`, and printed as Rust, TypeScript, Ruby and C++. All four give the published counts, play the games of the books, list the moves of sixty positions as python-chess does, and play one game by turns on one store. A page plays on the printed TypeScript.

One check was wider than what the gate holds: 4,000 positions out of random games, 98,324 legal moves, each written both ways, and why the game is over, printed TypeScript against python-chess 1.11.2. None differed. It was made with the program as it first landed; the rules have been written shorter since, and the vectors hold sixty of these positions.

## Spec errors

| # | What | Status |
|---|---|---|
| 1 | `it` that stands only inside a text was not seen: `(1..=n).map("{it}")` was `E-NAME-UNKNOWN`. The card knows no such exception | fixed |
| 2 | [The status](../../docs/idea/README.md#what-runs) says the core library runs but for `entries`; `Map.filter` is `E-UNSUPPORTED` as well | reported; written `m.values.filter(..)` here |
| 3 | `let own = 3;` is taken, and `own.max(2)` after it answers "expected an expression, found `.`": `own` is a word of the language, and nothing says so | reported |

Of the toolchain, each found by building or measuring this program:

| # | What | Status |
|---|---|---|
| 4 | a printed C++ app that recurses did not compile: `main.cpp` lacked an include | fixed |
| 5 | a printed Ruby app stopped at its first command: the claim of `current` needs a loop, and was asked before there was a machine to count it | fixed |
| 6 | printed Rust worked a constant out again at every use, so the tables of 64 squares were built again and again for one position | fixed: 3.1 s to 0.01 s for the opening three moves deep |
| 7 | the four apps kept different states: a state of a test module went into the store of three and not of Ruby, and then none of the three and Ruby could read each other's | fixed |
| 8 | the test engine worked the constants out again for every worker of every check | fixed |
| 9 | a printed Rust app whose program has a rule named `claim` imports a name it does not use, which clippy refuses | fixed |
| 10 | after a red check, looking for a mend took minutes where the check took seconds | the red check is said first now, and the search has a limit; a flag that leaves it out is promised |

## Surprises

- **Mutation found what planting did not.** Making the checks quick took out the games in which somebody castles, and with them the only check in `src/` that the rook moves too. The planted mistakes were still seen, because I had chosen them. `--mutate` took the statement away and said that nobody noticed. [What it said](README.md#mutation) is now the first thing I would look at after making a check cheaper.
- **Laws say what may not happen. That something may happen, no law here says.** Leave out the promotion to a knight, and every law stays green: they speak of the moves there are. Counts from outside and examples catch it.
- **Planting mistakes found three weak checks.** With the pawn taken in passing left on the board, no law was red: "a move takes at most one man" is also true of taking none. `an_ended_game_takes_no_move` was green without the guard it is there for, because the walk offered an ended game only moves that no position allows. And repetition compared by the text of a position was noticed by nobody: a test was missing.
- **How a check begins is most of what it costs.** The first laws walked up to forty moves from full boards: over 180 s of processor time on every side. They now look at most one move on from thirteen positions of few men, chosen so that an exception is near.
- **Numbers are not drawn evenly, and that decides what is seen.** Of a range `0..=12`, 0 was first drawn after 5 runs and 6 after 19 (means over 20 seeds), so a mistake that shows in one position in the middle was missed with one or two seeds of five. The remedy was to let each exception show in more than one position, not to draw more.
- **A constant is a seed for the draws.** A position drawn at random is almost never lawful, and `E-GEN` says so. With a constant that lists lawful positions, drawn values are often one of them, or one with a single thing changed. That is good, and I did not find it in the docs.
- **What is asked needs no law.** The first draft stored the verdict and the legal moves beside the position, and needed a law that they are never stale, which must name every rule that writes them, also those of other modules that only call `play`. Asking instead of storing took away two states, the law and half of each rule's `@uses`.
- **`match` is no expression inside a lambda, an `and` or a pair of parentheses.** It may stand after `=`, `return` and the `=>` of an arm, so a lambda that chooses needs a block and a `return`.

What I would have written, had it run:

| Wanted | Instead |
|---|---|
| a type that says how it is shown, so that a counterexample prints a position as its text | a map of squares in every report, and arguments small enough to look up |
| how much a law is sampled, in the program: a step here works out every move of a position | cheap checks, and a word in `CLAUDE.md` |
| a generator beside a type, where a claim is tight | a list of constants, and a function that walks on from them |
| `Text.upper`, the letters of a text, `Map.entries` | lower case taken from upper case, `t.drop(i).take(1)`, `b.keys` and `b[it]` |

## Numbers

Method: user CPU seconds of `/usr/bin/time`, on a machine with 8 cores that did much other work at the time, so these are rather too high than too low. Three runs unless said otherwise; the smallest and the largest are given. The time to start the program is in all of them.

| Ways to make n moves from the opening | n = 3: 8,902 | n = 4: 197,281 | n = 5: 4,865,609, one run |
|---|---|---|---|
| Rust | 0.01 | 0.32 to 0.33 | 6.71 |
| C++ | 0.01 | 0.39 to 0.41 | 9.20 |
| Ruby | 0.76 to 0.83 | not asked | not asked |
| TypeScript | 1.11 to 1.44 | not asked | not asked |

| The checks | |
|---|---|
| `spec-lang test src --no-cache`, 168 checks, three runs, the optimised development build of the toolchain | 3.1 s |
| the 146 checks on a runner of GitHub, by the clock, one run | 0.9 s |
| the gate on such a runner, by the clock, two runs | `spec` 10 s, `apps` 66 s and 68 s |

The gate was to stay under a minute on an idle machine. I had no idle machine to try it on.

| The source | Lines |
|---|---|
| the rules, the opponent, the texts and the commands, `src/chess/*.slg` without the laws, lines that are not blank | 854 |
| laws and tests | 645 |

## Verdict

**The rules are easier to trust than to write.** One sentence, that no move leaves its own king attacked, replaces special cases for pins and double checks, and the published counts came out right the first time the program ran. The four languages agree on every move, every text and every choice of the opponent that was asked, and a store written by one is read by the others.

What the laws are worth is a different thing from what I took them to be. They are strong where a thing can be said twice, a quick way and a plain one, a move and its mirror image. They are silent where something is missing, and there examples from outside did the work. Neither replaces asking `--mutate`, which found the holes that I had made myself.

Against it: a position in a report is still a map of squares; a check has to be made cheap by hand; and printed TypeScript takes over a second for a count that printed Rust and C++ have in a hundredth.

## Limits

- One program by one author with the documentation at hand.
- python-chess and this program could share a mistake in how the rules are read. The counts of moves were published by others, and I have not looked into how independent they are of each other.
- The numbers are of a busy machine. Compare the columns, not the numbers with those of another day.

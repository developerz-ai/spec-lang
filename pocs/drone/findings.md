# Findings

## Result

**Done.** `spec-lang test src --deny warnings`: 35 checks pass. All four programs are printed by `spec-lang build` with no line written by hand, pass their own gates and write the log of the 33 s flight with the same SHA-256 as the interpreter. An independent program that flies the same description comes within 0.011 mm of it. Each of the fourteen planted mistakes is seen by the law it is there for.

## Spec errors

What the checks and the outside values found in the first version of the source, before any backend existed.

| # | Found by | What | Status |
|---|---|---|---|
| 1 | a planted mistake that no law saw | a pilot that never learns the wind passed every law: each was over before a steady wind had pushed it far | fixed: `holds_its_place`, eight seconds in the strongest wind |
| 2 | the same, planted later | a pilot that corrects its height at half the speed takes 2.9 s to a height 2 m off, and nobody asked: 27 of 30 checks passed | fixed: `reaches_a_new_height`, within 10 cm after 1.5 s and past it by no more than a twentieth. It costs 1.6 s of processor time in 49 |
| 3 | `back_after_a_gust` | the law was wrong, not the pilot: it asked for half a metre along 2.5 s after the gust began, and the model says 2.82 s | fixed: the law asks three seconds after the gust began |
| 4 | the independent model | the two flights were 1 cm apart: the model let the lift go down to a tenth of the weight, the description says 0.5 N | fixed in the model |
| 5 | `a_lost_reading_is_no_matter` | the very first reading is not like the others: before it the motors were asked for nothing but to hover | the law begins with the second, and says so |

The first run of `--mutate` also found 11 changes of `plan` and 26 of `log` that nobody noticed: a point with four decimals, a twenty-first point, which points of a plan count as reached. Each has an example now.

## Surprises

- **Finding a mistake takes the question that it is about.** A pilot that corrects its height at half the speed is steady, stays within its motors, holds its height in a gust and never touches the ground: 31 of the 35 checks are content with it. Among them is `back_after_a_gust`, which asks how the machine comes back to where it was, and not how fast it gets anywhere new. That is what a step to a new height asks. Two others notice, the comparison with the independent model and the example of a log, and they notice every change, a better pilot too.
- **Two programs from one description find a slip in either.** The one they found was in the model, 1 cm in a flight of 33 s. It had another least lift than the description, a number that no law names.
- **The same bits need no effort in the program.** Its source says nothing about it: `libs/science` works out sine and cosine from the four operations, and the printers keep the order of every sum.
- **What a law costs is a question of its own.** A second of flight is 50 samples and about 60 ms of an unoptimised interpreter, so a law of 100 flights is asked over 1 to 3.3 s of each, and longer flights are single tests.

## What the language did not have

| Wanted | Answer of the toolchain | Written instead |
|---|---|---|
| the letters of a text, `t.split("")` | accepted by the checker, refused while it runs: `E-TYPE-ARITY`, "`split` takes one non-empty Text" | `drop(i).take(1)` for each place |
| a number read from a text, `"20.5"` to a Float | no such function | twenty lines in `plan.slg` |
| the parts of a pair, `let (a, b) = pair;` | `E-PARSE` | `match` with one arm |
| vectors, `at + speed * dt` | no operators on records | a field for each direction |

## The toolchain

| Found | Where | Status |
|---|---|---|
| an app without a type that plain data can hold printed `.to_data()` without importing it | Rust printer | mended: what a call needs is imported |
| a controller has a name with a capital, and `clippy -D warnings` refuses it for a function, and for the field that holds what the controller remembers | Rust printer | mended: `controller Pilot` is the function `pilot`, and `pilot_kept_m` what it remembers |
| a record with a Float, a Time or a quantity in an app: no such conversion in its runtime | C++ printer | mended |
| an app without state had an unused parameter | C++ printer | mended |
| `x - x` for "no number stays no number" is an error for clippy | `libs/science` | mended: `0 * x` |
| one step of `science.rk4` asked for seven slopes and not four | `libs/science` | mended: a slope and a step along it are two functions |

## Numbers

| What | How much | Method |
|---|---|---|
| source | 642 lines in `src/drone/`, notes, examples and laws included; the model has 143 | `wc -l` |
| checks | 35, 100 runs a property | `spec-lang test src` |
| all checks on the engine, nothing kept from before | 48 s of processor time | one run of `spec-lang test src --deny warnings --no-cache`, 8 cores that others were using, a debug build of the toolchain |
| the flight of 33 s, printed | C++ 0.02 s, Rust 0.03, TypeScript 0.36, Ruby 0.59, the interpreter 3.7 | processor time, the middle of three runs each, on one machine that others were using; a debug build of the interpreter |
| a step of `rk4` with four slopes and not seven | a flight of 25 s took 1.36 s and not 1.73 | processor time on the interpreter, two runs each |
| changes that `--mutate` made and no check noticed | 15 of 256: 8 of 83 in `pilot`, 6 of 52 in `log`, 1 of 23 in `air`, none in `plan` and `body`. Most are a `<` for a `<=` between two numbers that do not meet; one lets the pilot stop learning when a motor is below 1 N, where the source says 0, and nobody asks that | `spec-lang test src <module> --mutate`, one run a module |

## Verdict

A program about the physical world is what units, claims and laws are good for. The laws are the questions that somebody asks before a machine may fly, each is a few lines, and the toolchain answers with the start of a flight that breaks one. Three of the five errors above were in a law or in the model and not in the pilot, which is as it should be: the question is the hard part.

The same bits in four languages came without a line about it in the source. What it took was in the toolchain, and two of its printers could not build this app when it was first printed; the logs were the same from the first run of each.

Against it: a law over flights is dear on an interpreter, so each is asked over seconds and not minutes, and a text is taken apart by hand.

## Limits

- One program, written by one model session that also wrote its laws, planted its mistakes and wrote the model. A mistake we did not think of is in no table.
- Nothing here has flown. What the numbers of a real machine would do to the laws is not known.

# Findings

## Result

**Partly**, as of 2026-12-22. `spec-lang test src --deny warnings`: 241 checks pass. The printed TypeScript, Ruby and C++ give the 34 answers of `vectors/`, and so does the printed Rust, which is not in `gen/` yet: 33 places of it do not pass `clippy -D warnings`, and its printer is being mended.

## Spec errors

What the checks found in the first version of the source, before any backend existed.

| # | Found by | What | Status |
|---|---|---|---|
| 1 | `written_and_read_again`, run 85 of 100 | `Literal` allowed 10^18, which has nineteen digits and is not read back | fixed: eighteen digits in the type |
| 2 | the same, run 2,243 of 5,000 | the limit on a formula's length stood in the reader; a tree can be longer than anybody types | fixed: the limit stands where a text comes in, `content.read` |
| 3 | `worth_what_it_should_be`, calling a private rule with drawn arguments | `settle` took a list of cells and never ended when one stood in it twice | fixed: it takes a set |
| 4 | `the_history_is_what_was`, from a drawn start | undo is only right when every step of the history finds what it left, and nothing said so | fixed: a law, and a guard on the one rule that writes |
| 5 | `a_line_moves_what_is_there` | the law itself was wrong: it asked where a cell went after an insertion that was refused | fixed: it asks only when the reply is `Ok` |
| 6 | a planted mistake that no law saw | a block whose last line went kept its size and read the line after it. A line that comes in and goes out again never meets that case, and only an example knew | fixed: the first half of the law `a_line_moves_what_is_there` |
| 7 | the clock | a formula over a block of 7 million cells looked at each | fixed: it goes through the block or through the filled cells, whichever are fewer |

## Surprises

- **A second definition is the best law.** `plain.slg` is 65 lines and says what a sheet is worth by working everything out until nothing changes. The one law that holds `book` against it sees 7 of the 16 planted mistakes, and every one that is about recalculating.
- **Drawn starting worlds are worth their price, and the price is a rule of their own.** A law about states is an induction, so its trace must name every rule that writes, through every module. Laws of other shapes then start in sheets no example would build.
- **The small world matters more than the number of runs.** A cell drawn from the whole sheet is nearly never one that another formula reads. In a corner of four rows and three columns they meet: of the eight mistakes whose traces were counted, each was seen within the first 21 of 200.
- **The quiet mistakes need a check of their own.** With the way round a circle told backwards, every value is still an error of the right kind in the right cell, and the plain definition asks the same function, so it agrees. A property over nothing but who reads whom sees it in its smallest form, a circle of two.
- **What a law costs is a question of its own.** All checks took 114 to 126 s of processor time at first and take 49 s now. The law on the history copied the sheet at each cell of each step; it writes in place now. Two pairs of laws that ran the same traces are one law each. Three laws became properties of a drawn sheet, where that is enough. For two more it was not: 100 drawn sheets missed a mistake each that 200 traces of up to 40 steps had seen.

## What the language did not have

| Wanted | Answer of the toolchain | Written instead |
|---|---|---|
| `a.div(b, floor)`, whole division | `E-NAME-UNKNOWN`; `/` on `Int` is `E-OPEN` | `number.quotient`, division bit by bit: 11% of a run in TypeScript |
| `Num(_) \| Bad(_) => v` in a `match` | `E-UNSUPPORTED` | an arm for each, or `_`, which hides a variant added later |
| `let (a, b) = pair;` | `E-PARSE` | two `let`s and `.0`, `.1` |
| a lambda whose body is a `match` | `E-PARSE` | a block with `return match` |
| `type Writing = put \| undo;` in the module of those rules | `E-NAME-AMBIG` | the laws stand in a module of their own |
| a record field that is a function | refused | `calc.Sight` is a map of what a formula reads, filled before |

## The toolchain

| Found | Where | Status |
|---|---|---|
| `src/main.cpp` used `rt::budget` without including it | C++ printer | reported; `libs/pipe/real/cpp/main.hpp` includes it |
| `xs.fold(Set(), ..)` did not compile | C++ printer | reported; loops here |
| `Some(f(x)) else none` did not pass `tsc` | TypeScript printer | reported; the reader fails instead |
| adding to a set or a map sorted all of it again | Ruby runtime | reported and mended by its owner |
| a list handed to a function was copied, at each level of the parser | Rust printer | reported, being mended |
| each run looked for `E-SPECIAL` by reading the whole program again for each candidate, 3 to 4 seconds | `spec-lang test` | reported, being mended |
| a rule of another module that writes only through traced rules makes a law's trace incomplete | drawn worlds | reported; the laws stand on top of all modules |

## Numbers

| What | How much | Method |
|---|---|---|
| source | 2,100 lines in `src/sheet/`, notes, examples and laws included; 130 more in `src/sheet/tests/` | `wc -l` |
| checks | 241: 222 examples, 11 properties, 4 tests, 4 laws | `spec-lang test src` |
| all checks on the engine, nothing kept from before | 49 s of processor time | one run of `spec-lang test src --deny warnings`, 8 cores that others were using, a debug build of the toolchain |

## Verdict

The language paid for itself in the laws. What is recalculated is decided in one rule of forty lines, where a mistake is easy to make and hard to see, and 65 lines of plain definition show each of the classic ones in one to four edits. Against it: the source is wordier than it should be where it takes values apart, with no way to say two variants at once or to name the parts of a pair; laws that work out the whole sheet after every step of every trace are nearly all that a full run costs; and a law proves that the program agrees with its author, twice. Only the vectors speak for anybody else, and no running spreadsheet was asked.

## Limits

- One program, written by one model session that also wrote its laws and planted its mistakes. A mistake we did not think of is in no table.
- Times are processor time of single runs on a machine that others were using; they say which backend is slow, not how fast one is.

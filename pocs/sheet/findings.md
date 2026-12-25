# Findings

## Result

**Done**, as of 2026-12-24. `spec-lang test src --deny warnings`: 366 checks pass. The printed Rust, TypeScript, Ruby and C++ pass their own gates, those 366 checks among them, and each gives the 35 cases of `vectors/`. The page runs on the printed TypeScript.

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
| 7 | `--mutate` on `sheet.shift` | a block of which nothing is left could say `#NAME?` for `#REF!` and no check noticed; a person who deletes a column would look for a wrong name | fixed: two examples, and a case in `vectors/edits.txt` |
| 8 | the clock | a formula over a block of 7 million cells looked at each | fixed: it goes through the block or through the filled cells, whichever are fewer |
| 9 | `worth_what_it_should_be`, in a run that gave no answer | one cell in ZZ10000 made `table` a list of seven million texts, most of them empty, and `open` a map of as many cells, most of them with nothing in it | fixed: a row ends with its last cell in use, `csv.write` fills the lines up, `open` takes only what is typed. The file is the same, byte for byte. Printed Ruby wrote it in 25 s of processor time and does in 0.2 s; printed TypeScript did not open it again within five minutes and does in 2 s (one run each, on a machine with other builds) |

## Surprises

- **A second definition is the best law.** `plain.slg` is 66 lines and says what a sheet is worth with no index, no order and no history. The one law that holds `book` against it sees 7 of the 16 planted mistakes, and every one that is about recalculating.
- **Drawn starting worlds are worth their price, and the price is a rule of their own.** A law about states is an induction, so its trace must name every rule that writes, through every module. Laws of other shapes then start in sheets no example would build.
- **The small world matters more than the number of runs.** A cell drawn from the whole sheet is nearly never one that another formula reads. In a corner of four rows and three columns they meet: of the eight mistakes whose traces were counted, each was seen within the first 21 of 200.
- **The quiet mistakes need a check of their own.** With the way round a circle told backwards, every value is still an error of the right kind in the right cell, and the plain definition asks the same function, so it agrees. A property over nothing but who reads whom sees it in its smallest form, a circle of two.
- **What a law costs is a question of its own.** All checks took 114 to 126 s of processor time at first and take 49 s now. The law on the history copied the sheet at each cell of each step; it writes in place now. Two pairs of laws that ran the same traces are one law each. Three laws became properties of a drawn sheet, where that is enough. For two more it was not: 100 drawn sheets missed a mistake each that 200 traces of up to 40 steps had seen.

## What the language did not have

| Wanted | Answer of the toolchain | Written instead |
|---|---|---|
| `a.div(b, floor)`, whole division | the engine runs it; `spec-lang build` answers `E-UNSUPPORTED` | `number.quotient`, division bit by bit: 11% of a run in TypeScript |
| `Num(_) \| Bad(_) => v` in a `match` | `E-UNSUPPORTED` | an arm for each, or `_`, which hides a variant added later |
| `let (a, b) = pair;` | `E-PARSE` | two `let`s and `.0`, `.1` |
| a lambda whose body is a `match` | `E-PARSE` | a block with `return match` |
| `type Writing = put \| undo;` in the module of those rules | `E-NAME-AMBIG` | the laws stand in a module of their own |
| a record field that is a function | refused | `calc.Sight` is a map of what a formula reads, filled before |

## The toolchain

| Found | Where | Status |
|---|---|---|
| `src/main.cpp` used `rt::budget` without including it | C++ printer | mended |
| `xs.fold(Set(), ..)` did not compile as C++ | lowering | mended |
| `Some(f(x)) else none` did not pass `tsc` | TypeScript printer | mended |
| 33 places did not pass `clippy -D warnings` | Rust printer | mended |
| adding to a set or a map sorted all of it again: 500 formulas took 6.3 s and then 1.1, one run each by its owner | Ruby runtime | mended |
| a map was built again for each entry in its middle: 4,000 formulas took 24.0 s and then 8.6 | Ruby runtime | mended |
| `clang-format` was started without a file when most layouts were kept from before and one large file was left | C++ printer | mended |
| a list handed to a function was copied, at each level of the parser: 4,000 formulas took 0.34 s and then 0.19 | Rust printer | mended |
| each run looked for `E-SPECIAL` by reading the whole program again for each candidate, 3 to 4 seconds | `spec-lang test` | mended |
| a law stops drawing its starts when a rule of another module writes through one it traces | drawn worlds | open; the laws stand on top of all modules and name them all |

## Numbers

| What | How much | Method |
|---|---|---|
| source | 2,070 lines in `src/sheet/`, notes, examples and laws included; 200 more in `src/sheet/tests/` | `wc -l` |
| checks | 243: 224 examples, 11 properties, 4 tests, 4 laws | `spec-lang test src` |
| all checks on the engine, nothing kept from before | 49 s of processor time | one run of `spec-lang test src --deny warnings`, 8 cores that others were using, a debug build of the toolchain. A release build on GitHub's machines says 2.8 and 5.5 s |
| the gate on GitHub's machines | `spec` 25 s; `apps` 67 s, of which C++ 43 s, Rust 26, TypeScript 14 and Ruby 12 side by side, then the vectors and the page | one run of the legs `sheet-spec` and `sheet-apps` |
| changes that `--mutate` made and no check noticed | 2 of 39 in `shift`, answered above; none of 22 in `writer`. In nine other modules none of the 624 that came to an answer: 377 more ran past the time limit on a busy machine and say nothing, 13 were no program | `spec-lang test src <module> --mutate`, one run a module, 2026-12-22; the nine with an earlier compiler and before the laws were made cheaper |

A table of 1,000 rows with 4,000 formulas: a product, a running total that makes a chain of 1,000 cells, a `ROUND` and an `IF` in each row. Seconds of processor time of `sheet < table.csv`, the middle of three runs on 2026-12-22, 8 cores that others were using; the four answers are the same byte for byte.

| Printed as | One cell | 1,000 rows: read, worked out, written | The same and 100 edits, each at the head of the chain | Memory at most |
|---|---|---|---|---|
| Rust | 0.00 | 0.19 | 0.90 | 45 MB |
| C++ | 0.00 | 0.18 | 1.21 | 28 MB |
| TypeScript | 0.00 | 3.03 | 12.41 | 132 MB |
| Ruby, at first | 0.09 | 24.00 | 25.25, with 10 edits | 125 MB |
| Ruby, with maps kept another way | 0.08 | 8.60 | 10.72, with 10 edits | 139 MB |

The first Ruby built a map again for each entry that came into its middle: 45% of the samples at 500 rows stood in that one line. Its owner now keeps the keys in order beside the table. The second row of Ruby was measured the same way on the same day, after that change; the answer is the same byte for byte. Most of what is left is the reading of formulas, 58% by its owner's sample.

## Verdict

The language paid for itself in the laws. What is recalculated is decided in one rule of forty lines, where a mistake is easy to make and hard to see, and 66 lines of plain definition show each of the classic ones in one to four edits. Against it: the source is wordier than it should be where it takes values apart, with no way to say two variants at once or to name the parts of a pair; laws that work out the whole sheet after every step of every trace are nearly all that a full run costs; and a law proves that the program agrees with its author, twice. Only the vectors speak for anybody else, and no running spreadsheet was asked.

## Limits

- One program, written by one model session that also wrote its laws and planted its mistakes. A mistake we did not think of is in no table.
- Times are processor time of single runs on a machine that others were using; they say which backend is slow, not how fast one is.

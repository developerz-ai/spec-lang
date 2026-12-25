# Findings

## Result

- **Green:** `bin/check spec`: 96 checks, 17 of them laws over a network that delays, repeats and reorders; `gen/` is what the source prints; the scripts and the five rivals.
- **Green:** `bin/check apps`: each printed program passes its own gate, and all four give the known answers of `vectors/`.
- **Mixed company:** in all four seatings everybody reads what each program reads when it plays the story alone.

## Spec errors

What the docs or the toolchain got wrong, found by this program. Each was sent to its owner, 1 to 4 and 7 with a smaller program.

| # | Where | What | Status |
|---|---|---|---|
| 1 | printed Rust, `cli` store | a `Text` with a line break is written raw into the JSON store, and the program can never read that store again | fixed |
| 2 | `cli` store | Ruby kept the states of the modules whose rules the app reaches, the other three those of the whole program: neither read the other's file | fixed, as Ruby had it: each of the four reads what any of them wrote, and all write the same bytes |
| 3 | printed C++ | `xs.fold(Set(), (s, x) => s + Set(x))` did not compile | fixed |
| 4 | printed Rust | five clippy lints that `-D warnings` turns into errors, and a list constant in capitals prints as a function in capitals | fixed; the constant is still lower case here |
| 5 | printed TypeScript, runtime of the tests | `test/support/seen.ts` and `generate.ts` failed the linter of every printed project | fixed |
| 6 | `spec-lang --help` | did not name `--find`, `--in`, `--replay` and `--coverage`, which `src/README.md` has | fixed |
| 7 | `test --mutate` | a run could take a million steps and no more, so where honest work takes more, every change that got that far was undecided; and asked a second time it gave another answer, for what the cache answers took no steps | fixed |
| 8 | `E-PLACE-ASSIGN` in a `match` arm | `Undo(no) => gone.insert(x);` is refused with "use it as a statement", which it looks like; the arm needs braces, and the text does not say so | reported |

## Surprises

- **Laws passed because nothing happened.** The first laws were green on a program that threw away every change that came too early. A text that never got a change agrees with everybody. A law about agreement needs one beside it that says something arrives.
- **A private rule is a door.** The first model had a private rule `keep(who, did)` that stored what it was given. A trace may start from any calls of the module's rules, private ones too, so the laws were asked of worlds in which somebody had stored nonsense. So the page and the room hold no rule that takes ready-made data. Since then a start is no longer built of a private rule that only other rules call.
- **What a world is had to be said.** Half of the traces start from a drawn world. Three laws exist to say which worlds are histories at all. They were written because the toolchain showed a world that is none, and each has caught a planted mistake since.
- **A model needs its own measure.** With texts of any length and no end to the edits, one run took minutes, and most calls were refused for a place past the end. Seven changes, places that wrap round and a rule that brings all that is missing changed that: four planted mistakes that 200 traces had passed over are found by 200 traces now.
- **"0 that no check notices" was no answer.** `--mutate` on the walk, the shared text and the desk said that of 124 changes, and that 51 were stopped undecided. The cause was the toolchain's own bound on a run, finding 7. With the bound lifted there were some that nobody noticed, and rightly: no check ever cut more than there is, so the guard that refuses it could go. It has its cases now. Of 126 changes 112 are noticed, 7 are no program and 5 take too many steps. Two are noticed by nobody and change nothing: the first character of the walk sets `certain` or ends it, so what `certain` starts with is never read; and nobody types two pieces between the same two characters, for the first is in their own line when they type the second.
- **A small question with a big argument is dear.** `has(text, name)` took the whole text to read one number of it, and was asked for each change of each step. Every call checks the claims of what it is given, all the way down. Given only that number's map, and with the erasers of a text gathered once and not once per character, the dearest law fell from 11.9 to 5.8 processor seconds with the same toolchain and the same traces. Printed Ruby and TypeScript gained nothing by it.
- **What I would have written.** `for c in text` or `text.chars` instead of a `map` over `drop(i).take(1)`; `Text` to `Int` instead of a digit table; `event` for the network, which the engine runs and a build refuses, so the network is a list and three rules.

## Numbers

Method: 8 cores, shared with many other builds, so processor seconds and not wall time; one run each unless said, the toolchain's development build.

| What | Command | Processor time |
|---|---|---|
| every check on the engine | `spec-lang test src --deny warnings --no-cache` | 21 s |
| the same checks as printed Ruby | `gen/ruby/bin/test` | 70 s |
| the same checks as printed TypeScript | `gen/bun/bin/test` | 38 s |
| the history that splits the algorithm of 2019 | `spec-lang test rivals --find ..`, 1,000 traces of 25 steps | 0.5 s |
| 1,000 published histories as printed C++ | one process each, `together play` | 51 s |
| one published history as printed Ruby, without its JIT | the same, 6 runs | 3.9 to 4.6 s |

The gate on a hosted machine of GitHub, by the clock, one run: `spec` 10 s, `apps` 70 s, of which C++ 36, Rust 27, TypeScript 19 and Ruby 17, side by side, then the vectors 12 s. It was meant to stay under a minute and does not there.

## Verdict

**The form fits.** A network that delays, repeats and reorders is a list and three rules, and then "in every order of messages" is what a trace means. The definition of a published paper went in as three laws, and the question put to the program could be put to four others, which found the known fault in each.

**What it did not give.** The 200 traces of a law pass over the fault of Yjs when it is planted here; it took 1,000, in the smaller world of `rivals/`, to come by it, and the paper to know that it was there. A law says nothing about what never happens, and it took planted mistakes to see that one was missing. Five of the eight finds above showed only because the program is printed four times.

## Limits

- One author, one program, one algorithm. This paper states its definition so that it can be copied out as laws; that says nothing of papers that do not.
- The numbers were taken on a busy machine.

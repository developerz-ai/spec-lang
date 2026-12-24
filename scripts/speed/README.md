# What a run may cost

The leg `speed` of the gate counts the instructions that the processor carries out for `spec-lang test` on two proofs of concept, and holds each count against [`budget.json`](budget.json), in millions. It is red when a count is more than a tenth above its budget: the interpreter got slower, or it does more. It is red too when one is more than a fifth below it: something got faster, and the budget has to say so, or the gain can be lost again without a word.

| Count | What it stands for |
|---|---|
| `platformer`, `sheet` | a run in which nothing is known, on one thread, with eight traces of each law and eight runs of each property |
| `sheet, nothing changed` | a second run of the same program: the files are read, typed and hashed, and every check is known to pass |

`valgrind --tool=cachegrind --cache-sim=no` counts. Seconds hang on what else the machine does; instructions of one binary on one program do not: of the same binary the counts of two runs differed by two thousandths at most.

The binary is built as CI builds it, with `CARGO_INCREMENTAL=0`, wherever the leg runs: elsewhere in `src/target/tmp/speed/`, beside the incremental build that everything else there uses. An incremental build cuts the crates into more pieces, and less is inlined between them: on one machine on 2026-12-24 such a build took 1,674 M instructions for `platformer` and 3,941 M for `sheet`, where the other took 1,503 M and 3,654 M, one run each. So `--fix` with one would write up to a tenth too much. A binary named with `SPEC_LANG` is counted as it is.

A change that is meant to cost more, or that costs less, writes the counts of now with `bun scripts/speed/run.ts --fix`, and its message says why. `bin/check --fix` does not do it: nobody would hear of it.

## Limits

- An instruction is no second. A change that waits for memory more often can be slower with fewer of them.
- The binary is that of the development profile, as in the rest of the gate, not a released one.
- Eight traces are few: what only pays over many of them, such as the answers that are kept from call to call, shows less here than in a whole run.
- A change of one of the two programs moves its counts, and so does one of what is drawn: a law goes on with more traces while a rule it traces was only refused.
- Another version of the compiler moves every count. The margin takes in small steps; after a larger one the budget is written anew.

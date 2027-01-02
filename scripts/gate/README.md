# The gate

`legs.ts` is the table: a row for each leg with its inputs, its tools and its commands. `bin/check --help` runs it, `bin/check --list` names the legs, CI and the queue run the same rows.

## What a check owes

A check that had nothing to ask is green whatever is wrong. So each one, of a leg or run by hand:

- **is red when there is nothing to ask**, and says what is missing: no program, no file under a folder, a filter that leaves nothing, an empty part, no tool. A tool that is not installed leaves the leg to CI (`lacking` in `legs.ts`); a test does not skip itself.
- **says how much it asked**, on a line of its own: `asked: 697 slg blocks`. The words are the same in every run. [`asked.ts`](../lib/asked.ts) and [`asked.sh`](../lib/asked.sh) print it, and fail when the number is 0. A part of a leg says the number of the whole: `asked: 5103 checks compared on ts, 137 of them here`.
- **counts what it reads, not what it means to read**: a test over the programs of the corpus says how many it found and has a floor near that number, since one that reads 30 of 250 is as green as one that reads all.
- **is held by one fault that it saw**: whoever writes a check plants what it is for, and sees it red. For the rules of a program in `pocs/` a leg does it again at each landing that changes them: `<name>-planted` makes every mistake of its `mistakes/table.json`, and the checks named there have to be red. `planted` does the same for a library and a program of the corpus.

`scripts/commands.test.ts` asks commands with nothing left to ask; `filters.test.ts` holds each path that a leg gives to `bun test` against the tests there are, for `bun test a/ b/` is green when only `a/` has any.

### How much a leg asked

`numbers.ts` adds up what the log of a green leg says it asked: the lines `asked:`, and what nextest, `bun test`, `spec-lang test` and the linter count. `asked/<leg>.txt` has what it was, and `bin/check` holds the two against each other:

| Now | Then the leg is |
|---|---|
| less than nine tenths of a number, or none of it | red, also with `--fix`. Whoever means it takes the line out of the file, or deletes one that has no other, which the diff shows, and the next run with `--fix` or of the queue writes the new number |
| more than ten ninths of it | green; `--fix` and the queue write it anew |
| something that the file does not have | red with the line that is missing; `--fix` and the queue write it |
| nothing that is a number | red |

Nobody writes a number by hand. Tests of several crates that ran as one are held to their sum. Where one of them failed and the sum is short, none of them is green: the tests that are missing may be anybody's. No leg but `docs` reads the files, which looks for anything private in all there are, so a new number asks next to nothing again. A growth of less than a ninth is not written, and a fall is measured from the number before it.

A leg without a file is asked by the next landing, whatever that changes (`asked` in `legs.ts`), and gets its file there. On 2026-12-25 two new legs had landed just before this rule did, each landing green by itself, and no landing asked them again: they were red in the next whole gate.

A number that is held has to follow from the files that are there. One that a draw decides would fall by chance sooner or later, so a check that draws says how much it drew and holds the rest itself: `lark-diff` says 2,000 mutants, and is red by itself when less than a tenth of them is taken, or refused. Of fewer than ten each one counts: 4 printed files that become 3 are red.

### What was green with nothing

On 2026-12-25 the legs were asked on two states of the repository that nobody would land, on GitHub (`bin/try <legs> --commit <c>`): one without any program in `src/corpus/`, `pocs/*/src/` and `libs/*/tests/`, one with 31 of the 249 programs of the corpus. The cheap legs were asked on this machine in a copy without one `slg` fence.

| Green | Asked | Now |
|---|---|---|
| `one-store`, one part of `corpus-*` | 0 programs | red |
| `src/bin/corpus` and `src/bin/same` with a part that is empty | 0 programs | red |
| 9 tests of `cache`, `check`, `lir`, `verbs` over all programs | 31 of 249 | red: each has a floor |
| `fences.ts`, `whole.ts`, `quotes.ts` of `scripts/docs/` on a page without a fence or a quote | 0 | red |
| `slg-check` with a path that is not there beside one that is | the other one | red |
| `lark-diff` when both parsers refuse everything | 2,000 mutants that tell nothing apart | red |
| `site/scripts/check.ts` without a built site | 0 pages | red |
| `bin/pr` on a commit that no check of CI has run on | 0 checks | says so, and waits |
| `audit.ts` when the commands of a leg fail | what was opened until then | red |
| three tests of `trials`, one of `view` | nothing, for want of a binary or a folder | red |

### One fault for each leg

On 2026-12-25 each leg was asked on GitHub about a state with a fault planted for it (`bin/try <legs> --commit <c>`). Red counts only where the log names this fault: a leg can be red for what was planted for another, or because a linter saw what the fault left unused. A fault that changed nothing anybody could see was replaced by one that does. It was done once, by hand, and is not done again.

| Leg | Planted | Seen |
|---|---|---|
| `docs` | a link that leads nowhere | red |
| `queue` | two sides that each changed a row are a conflict already when one of them did | green; red since the rows have a test for each side |
| `scripts-lint` | a constant that nobody reads | green, for a warning of the linter was no error; red since it is |
| `scripts-tests` | `bin/pr wait` ends while checks still run | red |
| `trials` | a day of the scripted clock is shorter | red |
| `workflows` | an action named by a tag, which can move | red |
| `programs` | a rule of an example does not do what it promises | red |
| `planted`, `<poc>-planted`, all eight | the mistakes of their tables, which is what these legs do at each landing | red, each by the check that is named beside it |
| `fences` | a text where a number belongs, in a fence | red |
| `rust-lint` | a comparison that clippy wants said another way | red |
| `speed` | some hundred instructions more for each step of a run | red |
| `deny` | a licence is taken from those allowed | red |
| `devcontainer` | a tool is not in the image | red |
| `promises` | nine at once: five keys of `--json` with another name and one with another type, two flags, a signature of `core` | red, all nine named |
| `rust-texts` | the formatter takes a broken line for a whole one; a value that is just short enough is cut | red, both |
| `rust-ir` | JSON one level too deep; the sign of a sum of fractions; a declaration that moved is not followed; `--mutate` leaves conditions alone; a diagram shows other rules; an older ledger is called a newer one | red, all six |
| `rust-engine` | the parts of `Ok` and `Err` exchanged; a lost step of a pasted trace is not said; lengths of time are drawn another way; no body with a condition from `fill` | red, all four |
| `rust-engine` | a task that may run twice is not said; who calls is not asked at the write of a flow | green, both. The first is seen by the golden files of `rust-cli`, the second by `src/corpus/access-flow-asked` in `corpus-*`: that was asked on one machine, with a toolchain that has both |
| `rust-closures` | `all` and `any` exchanged, in closures alone | red |
| `rust-lir`, `hunt` | copies are made for tasks in place of the others; the lowest number of a range is outside | red, both faults in both legs |
| `rust-proof` | the kernel takes a step that is off by one; a case that cannot come is asked about | red, both |
| `rust-emit-rust` | `split` of a number gives one part too much | red |
| `rust-emit-rust` | the claim of a field that says how long another is does not hold for what is drawn | green. Seen by `src/corpus/machine-measured` in `corpus-rust` |
| `rust-emit-ts` | who calls is asked where the path says it; `<=` of fractions is printed as `<` | red, both |
| `rust-emit-ruby` | `<=` of fractions is printed as `<` | red |
| `rust-emit-ruby` | a half that a law names is a whole number where values are drawn near it | green. Seen by `src/corpus/draws-of-numbers` in `corpus-ruby`, which drew other values |
| `rust-emit-cpp` | a rule is called as a task | red |
| `rust-runtimes` | Rust: a part of the checks past the last one is taken; C++: `split` of a number is one short | red, both |
| `rust-cache` | a run ends at the first red check unasked | red |
| `rust-verbs` | a name with a dot is not put into words | red |
| `rust-cli` | `land --json` is refused; an editor is shown the wrong argument; names on the playground have their module | red, all three |
| `rust-cli` | `mcp`: behind a last page that is just full there is one more, which is refused | green; red since a test has such a text |
| `parser-diff` | an `if` without `then` is taken | red |
| `slg-fmt` | a program in another layout | red |
| `same` | the answers of `ask` in an order that hangs on the process | red |
| `same-few` | every other run of `test` leaves the digests out | red |
| `corpus-rust`, `-ts`, `-ruby`, `-cpp` | `trim` of each runtime leaves white space at the end | red, in all four |
| `strangers` | in each language an app calls addresses that are kept for others | red, in all four |
| `strangers` | Ruby: a run with a key is not woken when the time of its `race` is over | green; red since an app is asked by runs with a key and with a key of two parts |
| `one-store`, `strangers` | TypeScript: lines that were sent are kept as not sent, so the app says them for ever | neither came to an end, and GitHub ended both after 30 minutes; red since an app has a limit in both judges, which name it, after nine and seven minutes |
| `<poc>-spec`, `<poc>-apps`, all eight | one fault in printed code: C++ in `chess` and `sheet`, Ruby in `consensus` and `shop-api`, Rust in `drone` and `todo-app`, TypeScript in `platformer` and `together` | red, all sixteen |
| `<poc>-spec`, `<poc>-checks`, all eight | a byte of `gen/` is another; a lint warning in `src/` | red |
| `<poc>-apps` | with the row above 56 faults for the judges of each program, most in Ruby: vectors, wires, crowds, races, histories, a flight, the pictures and keys of a game; then 41 more in TypeScript, Rust and C++ | red, but for the page of `sheet` with a `SUM` that subtracts; red since its tests ask the example of the page |
| `printed`, `printed-built` | 32 faults in printed projects of four languages, which is what these legs do each time (`scripts/printed/`) | red, all |
| `<poc>-checks`, all eight | a condition of a rule is gone or turned | red |
| `platformer-assets` | a recipe makes another model than is committed | red |
| `consensus-libs`, `sheet-libs` | TypeScript: an answer taken for a failure; a refusal that reads otherwise | red |
| `quotes` | a page quotes another number than the tool prints | red |
| `try-it` | a command of README.md that does not work | red |
| `poc-template-spec`, `-apps` | a rule of the template counts twice | red |
| `editors` | `..<` has no colour | red |
| `play` | the first wrong edit of the playground is not the one of its example | green; red since a test asks for it |
| `site` | pages without a title | red |
| `site-lint` | a text where a number is declared; a file out of its layout | red |
| `site-printed` | the program of the front page is another than the one printed there | red |

A fault that a crate's own tests let through and another leg saw is no gap in the gate, and the table says which leg that is. Whoever changes such a place hears of it from that leg, not from the tests beside the code.

## Limits

- The floors in the Rust tests are written by hand, near what was there on 2026-12-25. They do not grow by themselves.
- The plugin for Neovim is asked on CI and where somebody has Neovim: `editors/test/others.test.ts` skips it elsewhere.
- One fault says that a leg can be red for what it is there for, not that it sees every fault of that kind.
- No verdict speaks of a number, for only a green run on these same files writes one. Files that come back as they were before their leg asked more are green unasked, beside the higher number: the next run of the leg is red then.
- A number says how much was asked, not how well: a test that lost its last `assert` counts as before. A fall of less than a tenth is not seen, nor several small ones until together they are more; after a growth that was not written it may be up to a fifth.
- The tests of the raylib runtimes that open a window skip themselves without a display. The legs that have them start one where `xvfb-run` is installed, as on CI.
- `spec-lang test` ends with 0 on a program without a check, for somebody who has just written the first type is not to be stopped. It warns, and so it does of a module that no check runs anything of (`W-LINT-NO-CHECK`): `--deny warnings`, which the gate and the workflow of `init --ci` have, makes it red. What ends in a `foreign` body is not named, as only a backend can run it.

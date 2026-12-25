# The gate

`legs.ts` is the table: a row for each leg with its inputs, its tools and its commands. `bin/check --help` runs it, `bin/check --list` names the legs, CI and the queue run the same rows.

## What a check owes

A check that had nothing to ask is green whatever is wrong. So each one, of a leg or run by hand:

- **is red when there is nothing to ask**, and says what is missing: no program, no file under a folder, a filter that leaves nothing, an empty part, no tool. A tool that is not installed leaves the leg to CI (`lacking` in `legs.ts`); a test does not skip itself.
- **says how much it asked**, on a line of its own: `asked: 697 slg blocks`. The words are the same in every run. [`asked.ts`](../lib/asked.ts) and [`asked.sh`](../lib/asked.sh) print it, and fail when the number is 0.
- **counts what it reads, not what it means to read**: a test over the programs of the corpus says how many it found and has a floor near that number, since one that reads 30 of 250 is as green as one that reads all.
- **is held by one fault that it saw**: whoever writes a check plants what it is for, and sees it red. For the rules of a program in `pocs/` a leg does it again at each landing that changes them: `<name>-planted` makes every mistake of its `mistakes/table.json`, and the checks named there have to be red.

`scripts/commands.test.ts` asks commands with nothing left to ask; `filters.test.ts` holds each path that a leg gives to `bun test` against the tests there are, for `bun test a/ b/` is green when only `a/` has any.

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

## Limits

- The floors in the Rust tests are written by hand, near what was there on 2026-12-25. They do not grow by themselves.
- Nobody on CI has Neovim, so its plugin (`editors/neovim/`) is asked only where somebody has it: `editors/test/others.test.ts` skips it elsewhere.
- The tests of the raylib runtimes that open a window skip themselves without a display. The legs that have them start one where `xvfb-run` is installed, as on CI.
- The gate that a printed C++ app brings along ends with `ctest`, which is green when it finds no test.
- `spec-lang test` ends with 0 on a program without a check, for somebody who has just written the first type is not to be stopped. It warns, and so it does of a module that no check runs anything of (`W-LINT-NO-CHECK`): `--deny warnings`, which the gate and the workflow of `init --ci` have, makes it red. A module whose rules only hear events or timers is not named.

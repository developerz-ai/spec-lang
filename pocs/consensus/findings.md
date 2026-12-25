# Findings

## Result

**Done.** One source of Raft, checked against the five guarantees of the paper's figure 3, printed as four programs that elect a leader and agree on a log over pipes. `spec-lang test src --deny warnings` passes all 71 checks. At default settings the laws alone find eleven of thirteen planted mistakes on at least one of five seeds, and six of them on every one. On no seed do they find the other two, the paper's figure 8 and the mistake of 2015: those need a start in the middle of their story.

## Spec errors

Places where the source, the card or the toolchain was wrong or silent.

| # | Found by | What | Status |
|---|---|---|---|
| 1 | the property `every_message_comes_back` | the codec wrote an empty cluster it could not read, and refused a term of 16 digits. No server had spoken yet | fixed: `Members` claims `self.size > 0`, a term has up to 30 digits |
| 2 | the toolchain's `E-VACUOUS` | with one move a step, drawn evenly, no trace of 1000 committed an entry: Leader Completeness held because nothing was ever complete | fixed in the program: a client's request finds a leader (§5.1), a leader speaks at once, and up to three messages arrive after each move |
| 3 | `--mutate` | 14 of 106 small changes of `server.slg` were noticed by nothing: figure 3 says nothing of a clause that only helps the cluster to go on | fixed: `raft.tests.turns` has an example for each clause |
| 4 | the vectors | two answers worked out by hand were wrong, the same in all four programs: `nextIndex` starts after the leader's last entry (figure 2), for a server that joins later too | fixed in the vectors, from the paper |
| 5 | a trace start | a private rule that only other rules call is a step of a "reached" start, with arguments nobody gives it. Every law failed on a turn no server can take | fixed in the toolchain: such a rule builds no start unless the law traces it. Here one public rule stands over pure functions |
| 6 | the card | a trace "starts from `@given`", says rule 2; `@given` on a law is `E-NOTE-PLACE` | open, decided: it will be allowed. Here `cluster.seen` holds the last world as text and a law says they agree, so that no drawn world is a start |
| 7 | C++ and the lowered form | a `fold` into a `Set` was lowered to a wrong type | fixed in the toolchain; the source uses a loop |
| 8 | the four stores | Ruby keeps the states of the app's modules, the others every state of the program | fixed in the toolchain: an app stores the states of the modules whose rules it can reach. One session leaves the same bytes in all four stores |
| 9 | clippy | the printed Rust does not pass its own gate's lints, 20 places | fixed in the toolchain |

## The mistakes

What finds them, and how fast. "One trace in" and the shortest history come from the packed copy of the model described under Numbers; the rest is the toolchain itself.

| Mistake | By a law, of 5 seeds | By an example | By a property from the middle, seed 0 | One trace in | Printed: calls, moves | Shortest known, moves |
|---|---|---|---|---|---|---|
| `vote_forgotten` | 2 | yes | yes | 702 | 9, 22 | 7 |
| `term_forgotten` | 5 | yes | yes | 34 | 4, 11 | 7 |
| `two_votes` | 5 | yes | yes | 23 | 8, 18 | 6 |
| `stale_vote` | 2 | yes | no | 283 | 11, 32 | 7 |
| `half` | 5 | yes | yes | 22 | 7, 15 | 15 |
| `overwrite` | 5 | yes | yes | 2 | 3, 5 | 5 |
| `gap` | 3 | yes | yes | 393 | 17, 38 | 21 |
| `older_log` | 5 | yes | yes | 11 | 5, 16 | 10 |
| `figure_8` | 0 | yes | yes | about 78,000 | not found | 21 |
| `stale_append` | 2 | yes | no | 3,160 | 15, 36 | not searched to the end |
| `cut_always` | 5 | yes | no | 25 | 6, 14 | 10 |
| `two_changes` | 2 | yes | no | 582 | 9, 21 | 14 |
| `early_change` | 0 | yes | no | about 193,000 | not found | 25 |

## What would help the sampler

Median moves until a mistake is found, from the packed copy, ten trials each.

| Mistake | 200 traces of 40 steps | the same moves in traces of 200 steps | weights drawn per trace | a pool of worlds reached |
|---|---|---|---|---|
| `vote_forgotten` | 49,276 | 85,791 | 53,840 | 48,343 |
| `stale_vote` | 30,762 | 69,231 | 7,439 | 12,751 |
| `gap` | 26,730 | 3,949 | 54,520 | 16,136 |
| `two_changes` | 66,191 | 25,138 | 122,229 | 60,946 |
| `stale_append` | 215,546 | 64,342 | 781,095, 7 of 10 trials | 634,922 |
| `early_change`, 4 trials | 17,502,597, 3 of 4 trials | 3,336,563 | not measured | not measured |

The pool also uses traces of 10 steps, so its column mixes two changes.

- **A given start is worth more than any change to the drawing.** Figure 8 breaks one trace in 78,000 from the beginning, one in 720 from the paper's state (b), one in 10 from (c). The mistake of 2015 breaks one in 321 from the middle of its story (five trials).
- **What runs today** is a property over a list of steps that replays them from a world a story made (`raft.tests.middle`). With 100 runs it finds figure 8 on 9 of 10 seeds and the mistake of 2015 on 4 of 10.
- **Longer traces help deep mistakes and cost shallow ones.** With the same number of moves, 200 steps in place of 40 found `gap` seven times sooner and `vote_forgotten` nearly twice as late. A mix of lengths follows from that, a longer default does not.
- **Weights drawn per trace, and a pool of worlds already reached, are no safe default**: each is faster on some mistakes and up to three or four times slower on others.
- **A printed history is not a short one.** Calls that change nothing stay in it, because taking one away shifts what the later picks mean.

## Surprises

- **A type is the generator.** What is drawn follows from how a move is written, so a move is written to be drawn: `Pick` is any number and means one of the messages under way. That is a cost: the type says how to test, not what happens.
- **No backend disagreed.** Four processes in four languages, 1298 lines, each asked of the other three as well: the same bytes.
- **The story tests catch what the laws miss, and only what their author knew.** Figure 8 and the example of 2015 are tests here because the literature has them. Nothing in this proof says how a mistake that nobody has published would be found.
- **The page needed no rule of Raft written again.** It replays the printed TypeScript, and a mistake is a build of the changed source.

## Numbers

One machine with 8 cores, shared with other builds the whole time (load average 130 to 210), so times are processor time (`user` of `time`) and not what a person waits.

| What | Number | Method |
|---|---|---|
| source | 593 lines in `src/raft/`, 350 in its tests, 44 in `src/apps/` | lines that are not blank |
| written beside it | 732 lines of shell, 170 of the library's four runtimes | the same, without tests |
| checks | 55 | `spec-lang test src --deny warnings` |
| those checks, interpreted | 36 s and 46 s | two runs with two builds of the toolchain, 53 of the 55 checks |
| the same, printed as Rust | 11.2 to 11.7 s | `gen/rust/bin/test`, seeds 0 to 4, 38 of the checks, all laws among them |
| the same, printed as TypeScript | 31 s | `bun test/run.ts`, one run, 51 of the checks |
| gates of the printed programs | Rust 29 s without its lint, C++ 127 s, Ruby 62 s | `gen/<backend>/bin/check`, one run each, compiler caches on |
| small changes to `server.slg` | 105: 96 noticed, 5 no program, 4 without an end, 0 that no check notices | `spec-lang test src raft.server --mutate --traces 10` |
| known answers | 13 cases, the same in all four | `vectors/`, `scripts/poc/vectors.ts` |
| lines four live processes were asked | 1298 | `bin/consensus run --check`, seed 1 |

The rates and the moves until a mistake is found come from a packed copy of the model, hand-written in Rust, because figure 8 needs millions of moves. It draws moves as the toolchain does: 40 steps, up to three arrivals after each, up to ten steps before. Three million moves at most in a trial, thirty million for figure 8 and the mistake of 2015. The five seeds of the toolchain fit these rates: what breaks one trace in 34 or fewer is found on every seed, what breaks one in 283 or more only on some.

## Verdict

**The laws are the paper's, and they work as far as the histories reach.** A mistake that shows within a few messages is found at once, with a history a person can replay. The mistakes Raft is famous for need an order of events that random histories meet about once in 78,000 and once in 193,000. For those the toolchain needs a start its author can name; it is decided and not built.

Figure 3 alone is also not enough to keep a program right: it says nothing of a clause that only helps the cluster to go on. Examples hold those, and `--mutate` is what showed which were missing.

## Limits

- One protocol, written by one model session that knew the paper and its published mistakes. The mistakes are planted, not made.
- Rates come from few trials, those of figure 8 and the mistake of 2015 from four. They say which way and how much, not to the digit.
- The packed copy is no part of this repository. It was compared with the printed TypeScript on 840 random histories of 80 moves over the program and its thirteen mistakes: the same final servers, the same messages by sender, receiver and term, and the same first broken law.
- The counts by seed and the histories in `mistakes/` were asked for with the toolchain `As of 2026-12-25`. When the sampler changes a seed draws other traces, and the command in a file prints another history; the one that is kept goes on breaking its law, and the gate replays it.
- Nobody but its author has used the page.

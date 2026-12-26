# From a save to the first error

`bin/loop` plants the same mistakes in the to-do app five times: in its spec-lang source ([`pocs/todo-app/src`](../../pocs/todo-app/README.md)) and in the four projects of `pocs/todo-app/out/`, which say the same by hand in TypeScript, Ruby, Rust and C++. After each save it runs what an author would run, and prints the seconds until the first line that says what is wrong.

| Side | After a save | Built before |
|---|---|---|
| `spec-lang` | `spec-lang test .` | its passes are kept, as after any run |
| `bun` | `tsc --noEmit`, then `bun test` | its packages are installed |
| `ruby` | the tests, with `ruby -w` | nothing: Ruby has no such step |
| `rust` | `cargo test`, debug | the same, so the compiler starts from its incremental state |
| `cpp` | `cmake --build`, debug, then `ctest` | the same, so only what reads the file is compiled |

[`mistakes.ts`](mistakes.ts) holds the mistakes: an operand that is missing, a name that nothing has, a number for a status, a counter that does not move, a rule that does nothing. A test plants each in every project, so one that no longer fits the app is red in the gate.

`bin/loop --programs` asks the same of larger programs, of spec-lang alone: the 75 mistakes in the tables of [sheet](../../pocs/sheet/README.md), [chess](../../pocs/chess/README.md) and [consensus](../../pocs/consensus/README.md), which their own gates plant, each once as it is and once with `--fail-fast`; and, in a module of its own in each program of `pocs/`, a word that nothing has and one that two libraries have. Before each run the results are put back that the green program left, so no run finds what the one before it kept.

What is timed runs alone, one side after another, in copies under `tmp/loop`. The first number of a cell is the first line that names the mistake, the second the end of the step that failed. After each mistake the text is put back and the project is run green again, untimed.

## Measured

On 2026-12-24, on a runner of GitHub with four threads that did nothing else, `bin/loop --runs 3` with `spec-lang` built as it is released (`scripts/release/build.sh`). Seconds, medians of three: the first line that names the mistake, and the end of the step that failed. A second round of all of it differed by a seventh at most. The project of `bun` had TypeScript 5.9.3 then and has 7.0.2 now, which is faster: its column is due to be measured again.

| Mistake | spec-lang | bun | ruby | rust | cpp |
|---|---|---|---|---|---|
| syntax: an operand is missing | 0.002, 0.002 | 0.51, 0.53 | 0.43, 0.44 | 0.05, 0.09 | 0.28, 0.36 |
| name: a name that nothing has | 0.004, 0.004 | 1.18, 1.20 | 1.99, 2.00 | 0.08, 0.11 | 0.29, 0.37 |
| type: a status is a number | 0.005, 0.005 | 1.17, 1.20 | 2.58, 2.58 | 0.10, 0.12 | 0.28, 0.34 |
| number used twice: a counter that does not move | 0.007, 0.15 | 1.20, 2.05 | 2.23, 2.23 | 0.85, 0.85 | 1.04, 1.54 |
| done does nothing: a rule that does nothing | 0.007, 0.08 | 1.19, 2.12 | 3.33, 3.34 | 0.84, 0.84 | 0.28, 0.47 |

Here `spec-lang` is the first to say each of the five. The last one `cpp` finds without a test: its compiler refuses a parameter that nothing uses.

## Limits

- A failing test of `bun` waits for `tsc`, which runs before it: `bun test` alone would say it sooner, and nothing about types.

- One small app. A larger one moves the numbers of each side in its own way.
- The projects of `out/` were written after the spec-lang source and by models, and their tests say what its laws say. An author who starts in one of those languages may have fewer tests or slower ones.
- `cargo check` or an editor's language server shows an error of type sooner than the tests do; so does `spec-lang lsp`. Neither is measured.
- A side whose tests draw random cases may find a mistake sooner or later on another run; `--runs N` gives the median of N.

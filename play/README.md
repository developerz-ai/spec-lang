# Playground

The interpreter of `src/`, compiled to WebAssembly, in one page. You write a program on the left. As you type it is parsed, checked, linted and tested in the browser, and random calls try to break its laws. When one breaks, the page shows the shortest way to break it: each call, its reply, what happened inside it, and the world before and after.

```bash
play/bin/build                 # writes play/dist/index.html
xdg-open play/dist/index.html  # or any browser; no server, no network
play/bin/check                 # the gate: build, types, lint, tests, every example against the native binary
```

`dist/` is output and is not committed. `index.html` holds everything, fonts and interpreter included, so the one file can be copied anywhere.

## The page

| Want | Do |
|---|---|
| start from a program | the names on top, or keys `1` to `5`; `#ledger`, `#ledger-guarded`, `#seats`, `#leap`, `#todo` in the address, and `#lesson-1` to `#lesson-10` |
| step through what broke a law | `←` `→`, or choose a call or a statement; the editor marks its line |
| step through a test that holds | choose it under "Every check" |
| take an edit that mends it | the button at the end of the line, or on the right: small edits are tried until one makes the check green and breaks no other |
| see whether the checks notice a mistake | "Break it for me" (`b`): a small wrong edit that a check catches, another one with each press, and which check it was, or that none catches any; `u` puts it back |
| send a program | "Copy a link" (`s`): the program is in the fragment of the link, which a browser never sends to a server |
| leave the editor, and return | `Esc`, `e` |

Each example makes one point: a missing guard that three passing tests do not see, the same program with the guard, two buyers and one seat, a table whose one row disagrees, and a program of five files, read from [`pocs/todo-app`](../pocs/todo-app/README.md).

## How it works

```text
keystroke -> page -> pool of workers, each with its own interpreter (src/crates/play)
             open: parse, check, lint                                      first answer
             tables, tests, properties                                     then
             every law on 8 traces                                         then
             every law that held, on the 200 traces of `spec-lang test`    then
             small edits that mend a broken check, each tried              last
```

| Rule | Because |
|---|---|
| The interpreter imports nothing | no clock, no random source, no network: a shared program can compute, and nothing else |
| A new keystroke replaces busy workers | WebAssembly cannot be interrupted; one spare worker stands ready, so the new program does not wait for a start |
| What a person asks for goes before what the page looks for by itself | "Break it for me" and a step through a test end a check or a search for mends when no worker is free; it begins again after the answer |
| A few traces first | trace number n is the same whatever the count, so what breaks early is shown early and is what the command line shows |
| The replay is a run | the page gets the counterexample as values and the interpreter runs it again, statement by statement; nothing is read from the report's text but how long the trace was before it was cut down |
| Text is never markup | a program from a link is somebody else's |

| Path | Holds |
|---|---|
| [`../src/crates/play`](../src/crates/play/src/lib.rs) | open, run, replay, explain, mend, break; answers in JSON; `boundary.rs` is all that WebAssembly exports |
| `src/engine/` | the typed boundary (`protocol.ts`, `interpreter.ts`), the workers, the order of checks |
| `src/page/` | the board (editor, stage) and the page around it; plain TypeScript and CSS. The [site](../site/README.md) puts the same board into its pages |
| `examples/` | the programs, except todo and the ten lessons of [`docs/learn`](../docs/learn/README.md) |
| `fonts/` | [Recursive](https://github.com/arrowtype/recursive) cut to four faces and Latin text, under the [SIL Open Font License](fonts/OFL.txt) |
| `scripts/licenses.ts` | the notices of Rust's standard library and of the fonts: `dist/LICENSES.txt`, and packed in the page, which is one file and may be passed on alone |
| `test/` | unit tests, and every example in WebAssembly against `spec-lang test --json`, check by check |

## Numbers

As of 2026-12-23, a runner of GitHub with 4 cores and no other job on it, headless Chrome 158, page opened from its folder.

| | Median | 90% within |
|---|---|---|
| ledger: from an edit to the answer of parse, check and lint | 3 ms | 4 ms |
| ledger: from an edit to the broken law, drawn | 10 ms | 12 ms |
| todo, five files: from an edit to the answer of parse, check and lint | 19 ms | 27 ms |

Method: [`bun play/scripts/measure.ts`](scripts/measure.ts), one run. 40 edits of one character at the end of the first file, 400 ms apart, for todo 700 ms; the page's own `performance.measure` entries `play:first-answer` and `play:first-broken`, which start in the editor's `input` event. The key press before that event and the paint after the last one are not in it. A machine that is busy takes many times as long.

The interpreter is about 4.5 MB, 1.7 MB gzipped; the page that holds it, with the fonts, is 2.5 MB.

## Limits

- It runs what the engine runs: a form the card promises and the engine refuses is `E-UNSUPPORTED` here too.
- A law that holds is `sampled`, on 200 traces of 40 steps with seed 0. It is not a proof, and there is no way here to ask for more traces or another seed.
- Evaluations nest 150 deep, against 30,000 on the command line, because a browser gives a worker a small stack. A program that recurses deeper fails here with `E-RUNTIME` and can pass there.
- A cut-down trace is short, not proven shortest: shrinking stops after 400 tries.
- What mends a check is looked for among one sign, number, name or order for another, and a guard that two parameters are not the same: 60 edits at the most. That none is offered does not say that there is none.
- "Break it for me" knows five kinds of edit: a guard gone, a write gone, `+` `-`, a comparison's neighbour, `and` `or`. Each is tried on 20 runs of every check that reads it, in a drawn order, until one turns a check red; one that no check sees is passed over, for it can also be one that changes nothing.
- It needs a browser that has `DecompressionStream` and `Map.groupBy`: the big ones do since the spring of 2024.
- A reload loses edits that were not put in a link. Files cannot be added, renamed or removed.
- The tests cover the interpreter, the workers and what the page computes. The [site](../site/README.md) presses its keys and buttons in Chrome; what it looks like was judged by eye, in Chrome too. No other browser was tried.

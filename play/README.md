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
| start from a program | the names on top, or keys `1` to `5`; `#ledger`, `#ledger-guarded`, `#seats`, `#leap`, `#todo` in the address |
| step through what broke a law | `←` `→`, or choose a call or a statement; the editor marks its line |
| step through a test that holds | choose it under "Every check" |
| take a suggested edit | the button at the end of the line, or on the right |
| see whether the checks notice a mistake | "Break it for me" (`b`): one small wrong edit, and who caught it, or that nobody did; `u` puts it back |
| send a program | "Copy a link" (`s`): the program is in the fragment of the link, which a browser never sends to a server |
| leave the editor, and return | `Esc`, `e` |

Each example makes one point: a missing guard that three passing tests do not see, the same program with the guard, two buyers and one seat, a table whose one row disagrees, and a program of five files, read from [`pocs/todo-app`](../pocs/todo-app/README.md).

## How it works

```text
keystroke -> page -> pool of workers, each with its own interpreter (src/crates/play)
             open: parse, check, lint                                      first answer
             tables, tests, properties                                     then
             every law on 8 traces                                         then
             every law that held, on the 200 traces of `spec-lang test`    last
```

| Rule | Because |
|---|---|
| The interpreter imports nothing | no clock, no random source, no network: a shared program can compute, and nothing else |
| A new keystroke replaces busy workers | WebAssembly cannot be interrupted; one spare worker stands ready, so the new program does not wait for a start |
| A few traces first | trace number n is the same whatever the count, so what breaks early is shown early and is what the command line shows |
| The replay is a run | the page gets the counterexample as values and the interpreter runs it again, statement by statement; nothing is read from the report's text but how long the trace was before it was cut down |
| Text is never markup | a program from a link is somebody else's |

| Path | Holds |
|---|---|
| [`../src/crates/play`](../src/crates/play/src/lib.rs) | open, run, replay, explain, break; answers in JSON; `boundary.rs` is all that WebAssembly exports |
| `src/engine/` | the typed boundary (`protocol.ts`, `interpreter.ts`), the workers, the order of checks |
| `src/page/` | editor, stage, style; plain TypeScript and CSS |
| `examples/` | the programs, except todo and the ten lessons of [`docs/learn`](../docs/learn/README.md) |
| `fonts/` | [Recursive](https://github.com/arrowtype/recursive) cut to four faces and Latin text, under the [SIL Open Font License](fonts/OFL.txt) |
| `test/` | unit tests, and every example in WebAssembly against `spec-lang test --json`, check by check |

## Numbers

As of 2026-12-21, one 8-core laptop shared with other builds (load average about 12), headless Chrome 159, page opened from its folder.

| | Median | 90% within |
|---|---|---|
| ledger: from an edit to the answer of parse, check and lint | 7 ms | 10 ms |
| ledger: from an edit to the broken law, drawn | 26 ms | 33 ms |
| todo, five files: from an edit to the answer of parse, check and lint | 63 ms | 103 ms |

Method: 40 edits of one character at the end of the first file, 400 ms apart; the page's own `performance.measure` entries `play:first-answer` and `play:first-broken`, which start in the editor's `input` event. The key press before that event and the paint after the last one are not in it. On 2026-12-23 `play/bin/build` says: the interpreter 3,432 kB, 1,328 kB gzipped; the page that holds it, with the fonts, 1,917 kB. The times above are from before it grew.

## Limits

- It runs what the engine runs: a form the card promises and the engine refuses is `E-UNSUPPORTED` here too.
- A law that holds is `sampled`, on 200 traces of 40 steps with seed 0. It is not a proof, and there is no way here to ask for more traces or another seed.
- Evaluations nest 150 deep, against 30,000 on the command line, because a browser gives a worker a small stack. A program that recurses deeper fails here with `E-RUNTIME` and can pass there.
- A cut-down trace is short, not proven shortest: shrinking stops after 400 tries.
- "Break it for me" knows five kinds of edit: a guard gone, a write gone, `+` `-`, a comparison's neighbour, `and` `or`. A break nobody catches can also be one that changes nothing.
- It needs a browser that has `DecompressionStream` and `Map.groupBy`: the big ones do since the spring of 2024.
- A reload loses edits that were not put in a link. Files cannot be added, renamed or removed.
- The tests cover the interpreter, the workers and what the page computes. Layout, keys and drawing were tried by hand in one browser, Chrome 159, without a screen; no other browser was tried.

# Golden programs

Programs `spec-lang test` must refuse, warn about or block, edits `spec-lang edit` must refuse, claims `spec-lang prove` must refute, and what they must say. `crates/cli/tests/golden.rs` runs every one with the real binary: `../bin/test cli golden`.

```text
<CODE>/<name>/main.slg      one program; more .slg files when it needs more modules
<CODE>/<name>/want.txt      optional: the whole report
<CODE>/<name>/want.json     optional: the whole `--json` reply, laid out over lines
<CODE>/<name>/refused       optional: `lir <code>` when the engine runs the program and the LIR must refuse it
<CODE>/<name>/edit.json     instead of a test run: the request `spec-lang edit -` gets; the program itself is well
<CODE>/<name>/prove         instead of a test run: `spec-lang prove` with the flags in this file
<CODE>/<name>/src/, libs/   instead of main.slg, when the program needs a library of its own
```

| Rule | Means |
|---|---|
| Marks are exact | a line ending in `//~ E-CODE` gets that diagnostic and no other; a line without a mark gets none. `//~ E-A E-B` is two diagnostics on one line, `//~ E-A E-A` the same one twice |
| No line, no mark | a diagnostic about no text of the program (`E-LOAD`, `E-EDIT`) needs the directory of its code |
| One verdict | exit 0 when only warnings and `B-FOREIGN` were reported, else 1; a `W-` case is red under `--deny warnings`. A panic, a signal, a usage error or a hang fails the case, whatever was printed |
| Every code, both ways | a code of [`codes.md`](../crates/diag/codes.md) without a directory here fails the test, and so does a directory without a code. A code under Reserved has none: whoever reports it first moves its row up and adds the directory. The two that name a defect of the prover have none: a program that got one would be a reason to mend it |
| `E-UNSUPPORTED` | one case per form the toolchain refuses. Whoever builds the form deletes the case |

Add a case: write the program with its marks and run the test. For a whole report, `touch want.txt` (or `want.json`) and run with `BLESS=1`, which rewrites the reports that exist and never a mark; then read the diff. Reports are kept without the paths of this machine (`<dir>`, `<repo>`) and without times.

Pin what the toolchain should say. When it says something poor, mark the code and the line, keep no report, and say so to whoever owns the message.

## Limits

- Marks pin the code and the line, not the column, the message or the edits: only the cases with a `want.*` file do that.
- A form refused by its name alone sits under the code it gets, as `E-NAME-UNKNOWN/core-now`.
- Every case runs with the default seed and counts, on one worker.

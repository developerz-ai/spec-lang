# `pipe`

A program that stands in a pipe: all of standard input goes in at once, with the words after the program's name, and what it writes comes out when it has ended well. `cli` has a command per rule and a store, and no way to hand a rule the input; this library has the input and nothing else.

| Adds | Form | Means |
|---|---|---|
| trigger | `@on(piped)` on a rule of `(input: Text, words: List[Text])` | the rule is the program: one run is one call |
| app note | `@bin("sheet")` | the executable's name |
| handler `out` | `out.write(text)` in a rule; effect `out.write` | the text as it is, with no line end added; nothing of a refused rule |
| test handler | `out.text` in a test | everything written so far |

A refusal is `error: <the failure>` on standard error and exit code 1; input that is no UTF-8 is exit code 2. The four runtimes are in [`real/`](real/), about 60 lines each.

## Limits

- The whole input is in memory before the rule runs, and the output before any of it is written.
- The rule's parameters are not checked against the two that a runtime passes: another shape is found when the program runs.
- Nothing here reads a file, the environment or a terminal, and there is no note that keeps a state: one run is one call, and what it leaves in a state is gone with it.

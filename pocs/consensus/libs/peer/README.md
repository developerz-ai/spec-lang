# `peer`

A program that stays and answers lines, for one of several processes on a wire. The library of this proof of concept: `use peer;` finds it in `pocs/consensus/libs/`.

| Adds | Form | Means |
|---|---|---|
| app note | `@serves` | the app does not end after one command: it reads lines from standard input until that ends |

Commands, arguments, `@bin` and `@store` are [`cli`](../../../../libs/cli/README.md)'s, and so are their runtimes: a line is one run of a command. It stands before `@bin`, because the first library that can run an app does.

| On the wire | |
|---|---|
| in | a command and its arguments, a tab between them: `hear⇥2 1 3 yes` |
| out | `> ` and a line, for each `out.line` of the rule |
| out, last | `ok`, or `no <why>` when the rule refused, the line was no command, or the store could not be used |

The store holds the new world before the first line goes out: `cli` sends a rule's lines after its commit. A process that is killed between the two has stored and not answered, which on a network is a lost message.

## Limits

- Every line reads and writes the whole store, so a line costs what the world weighs.
- No clock: whoever holds the other end says when time has passed.
- An argument cannot hold a tab or a newline.

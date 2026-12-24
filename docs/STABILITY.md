# Stability

What a version of spec-lang promises from 1.0.0 on, and what may move. Versions follow [Semantic Versioning](https://semver.org). A 0.x version promises none of it.

## What stays through 1.x

A program that one 1.x version checks without an error is checked without one by every later 1.x, and means the same there.

| Promised | Means |
|---|---|
| **The meaning of a program** | the same calls from the same world give the same replies, the same failures and the same world after, in the interpreter and in every language that prints the program |
| **The grammar and [the card](idea/01-language-card.md)** | what parses goes on to parse; a form keeps its meaning. No word that could be a name becomes a reserved one |
| **[The core library](idea/28-standard-library.md)** | no name goes, and none gives another answer |
| **[The diagnostic codes](../src/crates/diag/codes.md)** | a code keeps its meaning. One that nothing reports any more is not used again for something else |
| **[The reply of `--json`](../src/README.md#the-reply)**, the options, the exit codes | no key goes or changes its type. Exit 0 is well, 1 is red, 2 is a question that was asked wrongly |
| **The tools of `spec-lang mcp`** | no tool and no argument goes, and none that could be left out is asked for |
| **What a project keeps** | `spec-lang.lock` and `spec-lang.ledger` of an earlier 1.x are read. The ledger may lose a claim to a new prover, and says so |
| **What a printed app keeps** | [the store file](../libs/cli/real/README.md#the-store) of an app is read by the same app printed by a later 1.x, in any of the languages |
| **The library `cli`** | an app's commands are called as before |

## What may move

| Moves in | What |
|---|---|
| any version | the words of a message, the layout of a report for people, the speed, the text of printed code and how it is split into files, where the cache is and what is in it |
| any version | an answer that was wrong: one that disagrees with the card, or one language that disagreed with the interpreter. The changelog names it, with a program that shows both answers |
| a minor version | the random values that a seed draws. So a law that was green can turn red on a mistake that was always there; the counterexample is a run of the program and stays one |
| a minor version | what a target refused as `E-UNSUPPORTED` may run there, and what is kept as `E-RESERVED` may get its meaning. New forms, codes, keys, tools and options come; a reader of `--json` passes over a key it does not know |
| a minor version | a new warning. Whoever runs `--deny warnings` in CI pins the version there |
| a minor version | every library but `cli`, and the toolchain that a printed program needs. The changelog says what to change |

What the docs call design and [the status](idea/README.md#what-runs) lists as refused is not promised.

## How something goes

Nothing that is promised goes within 1.x. What 2.0.0 is to be without is first named by a minor version: in the changelog, and as a warning at each place that uses it, with the edit that takes its place. It works until then.

## Security fixes

| Version | Gets them |
|---|---|
| the newest 1.x | yes, as a new patch or minor version |
| an older 1.x | no: going to the newest changes no program |
| the last 1.x, once there is a 2.0.0 | for six months from its day |
| 0.x, once there is a 1.0.0 | no |

How to report one: [SECURITY.md](../SECURITY.md).

## What holds the promise

| Promise | Asked at every change |
|---|---|
| meaning, core library, store file | [the corpus](../src/corpus/README.md): the interpreter and every printed language give one answer, check by check, and `app-store` reads and writes the same bytes in each |
| grammar | the reference grammar and the parser read every program of the repository, and reject the same broken ones |
| codes | every code that can be reported has a program that gets it, and none outside the list is reported ([golden](../src/golden/README.md)) |
| the reply | `crates/cli/tests/envelope.rs` pins the keys of each verb |

These hold a version against itself.

## Limits

- No check yet compares a version with the one before it. Until one does, that half of the promise rests on review.
- The promise is about programs that the checks accept. What a form that is kept as `E-RESERVED` will mean is not decided.
- Nothing has been deprecated, so nobody has seen such a warning.
- `foreign` code, the C library behind it and the language a program is printed in have versions of their own.

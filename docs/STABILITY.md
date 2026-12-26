# Stability

What a version of spec-lang promises from 1.0.0 on, and what may move. Versions follow [Semantic Versioning](https://semver.org). A 0.x version promises none of it.

## What stays through 1.x

A program that uses only the core and the library `cli` keeps its meaning through 1.x. A later version may find an old mistake in it with other draws, or bring a warning; see [What may move](#what-may-move).

| Promised | Means |
|---|---|
| **The meaning of a program** | the same calls from the same world give the same replies, the same failures and the same world after, in the interpreter and in every language that prints the program |
| **The grammar and [the card](idea/01-language-card.md)** | what parses goes on to parse; a form keeps its meaning. No word that could be a name becomes a reserved one |
| **[The core library](idea/28-standard-library.md)**, the notes of the card | no name goes or changes its signature, and none gives another answer. A note stands where it stood. A new name breaks no program that has it already: what the program or a library that it uses calls so goes before it |
| **[The diagnostic codes](../src/crates/diag/codes.md)** | a code keeps its meaning. One that nothing reports any more is not used again for something else |
| **[The reply of `--json`](../src/README.md#the-reply)** | no key goes, changes its type or is left out where it was there each time. A path in it has `/` between its parts on every system, and a command takes it back as it stands. What is not promised of it is named there |
| **The commands and their options** | none goes, and none takes less than it did. For work on the toolchain itself are `parse` and `lir`, and for its own tests `build --batch`, `prove --self-check` and `test --digests`: their help says so, and they may go |
| **The exit codes** | 0 is well, 1 is red, 2 is a question that was asked wrongly. 3 is of `land` and `retrace`: nothing is red, and somebody has to look. A change makes something weaker and no commit says a word of it; some calls of the log could not be made again |
| **The tools of `spec-lang mcp`** | no tool and no argument goes or takes less, and none that could be left out is asked for |
| **What a project keeps** | `spec-lang.lock` and `spec-lang.ledger` of an earlier 1.x are read. The ledger may lose a claim to a new prover, and says so |
| **What a printed app keeps** | [the store file](../libs/cli/real/README.md#the-store) of an app is read by the same app printed by a later 1.x, in any of the languages |
| **The library `cli`** | an app's commands are called as before, and a refusal is one line on standard error that begins with `error: ` and the name of the error. The sentence behind it may be worded anew |

## Where it runs

| | Linux, x86-64 and arm64 | macOS, Intel and Apple silicon | Windows, x86-64 |
|---|---|---|---|
| `spec-lang` itself: check, test, edit, prove, `build` | yes | yes | yes |
| the apps that `build` prints | yes | yes | no: they are printed there, and run on the other two and in WSL 2 |

Every change is tested on Linux. On Windows the toolchain's own tests run [once a week](../.github/workflows/windows.yml) and before a release, without those that run what is printed; on macOS a release is installed and prints and runs README.md's first app in every language.

## What may move

| Moves in | What |
|---|---|
| any version | the words of a message, the layout of a report for people, the graph that `view --format json` prints, the speed, what one step of a `--budget` is, the text of printed code and how it is split into files, where the cache is and what is in it |
| any version | an answer that was wrong: one that disagrees with the card, or one language that disagreed with the interpreter. The changelog names it, with a program that shows both answers |
| a minor version | the random values that a seed draws. So a law that was green can turn red on a mistake that was always there; the counterexample is a run of the program and stays one |
| a minor version | what a target refused as `E-UNSUPPORTED` may run there, and what is kept as `E-RESERVED` may get its meaning. New forms, codes, keys, tools and options come; a reader of `--json` passes over a key it does not know. A new note or kind of the language yields to a library that has one of its name: whoever uses that library gets what it meant there, and a warning that names both |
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
| exit codes | `crates/cli/tests/`: `usage.rs`, `land.rs`, `retrace.rs` |

These hold a version against itself. Two more hold it against the one before:

| Promise | Asked at every change |
|---|---|
| codes, reserved words, names and their signatures, notes, commands and options, tools and their arguments, the keys of `--json` and the kinds of their values | [`promised.json`](../scripts/release/promised.json) has them as the last release did. The leg `promises` asks the toolchain for its own, and is red when one is gone or of another kind. What is new it lists, for the changelog |
| what a project and an app keep | [`src/kept/`](../src/kept/README.md) has a program, a lock file, a ledger and a store of each release: all are read, and the program and its app do the same in every language |

## Limits

- The meaning of a program is compared with that of the version before on the programs of `src/kept/` alone. For any other it rests on tests that a change could take away with what they test, and so on review.
- That a new note or kind yields to a library's is not built, for there is none yet: today a library may take no name of the language (`E-LIB-FORM`). Its place is `is_core_on` in `src/crates/ir/src/lower/note/mod.rs` and `CORE_KINDS` in `src/crates/ir/src/expand/mod.rs`.
- A key of `--json` is on the list once one of the questions that are asked has shown it. The few that none can show are named in `scripts/release/promised.ts`.
- That a word which is to go is named first, with a warning, rests on review: there is no check of it, and no code for such a warning.
- The promise is about programs that the checks accept. What a form that is kept as `E-RESERVED` will mean is not decided.
- `foreign` code, the C library behind it and the language a program is printed in have versions of their own.

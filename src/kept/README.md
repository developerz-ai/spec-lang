# What a release keeps

A folder for each version of this major one, as a project of that version lies on a disk: a program, its `spec-lang.lock` with the name that a declaration had before, its `spec-lang.ledger`, and in `runs.txt` the store of its app. Every later version reads them ([stability](../../docs/STABILITY.md)), and that is asked:

| Of | By |
|---|---|
| the program, its lock file, the store | [the judge](../corpus/README.md#the-judge): each check in the interpreter and in every language, and the app of each on the bytes of that store |
| the lock file and the ledger | `crates/ledger/tests/kept.rs` |

Nobody changes a folder of a release, nor lays its sources out anew. `scripts/release/bump.ts` writes the one of its version. Before 1.0 there is one of the version in work, so that the step and its readers are tried: when a format changes, `bun scripts/release/keep.ts` writes it anew.

## Limits

- Each is a copy of `src/corpus/app-store`, so what another program would have shown is not here.
- A ledger is read, no more: which claims a later prover still earns nobody promises.

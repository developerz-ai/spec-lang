# `core`

What every program has without a `use`. It travels inside the toolchain (`src/crates/ir/src/core.rs`); a `use core;` never looks for this directory.

| File | Holds |
|---|---|
| [`members.slg`](members.slg) | the members of the built-in types: a signature each, as [28](../../docs/idea/28-standard-library.md) lists them |
| [`vocab.slg`](vocab.slg) | types (`Rounding`, `Ordering`, ...), `now`, `crash`, the triggers `every` and `tick`, and the handlers `clock` `random` `Id` `net` `store` `tasks` |

`foreign engine "clock.now"` names a meaning the toolchain gives (`src/crates/ir/src/native.rs`), never a call into another language.

## Limits

- A program cannot name anything of `vocab.slg` yet: `now()` is `E-NAME-UNKNOWN`, `@on(every(6h))` is `E-UNSUPPORTED`.
- Of `members.slg` the toolchain reads which members take a function and which change a place. It does not check a call against its row; a member that is listed and not built is an error when it runs.

# `core`

What every program has without a `use`. It travels inside the toolchain (`src/crates/ir/src/core.rs`); a `use core;` never looks for this directory.

| File | Holds |
|---|---|
| [`members.slg`](members.slg) | the members of the built-in types: a signature each, as [28](../../docs/idea/28-standard-library.md) lists them |
| [`vocab.slg`](vocab.slg) | types (`Rounding`, `Ordering`, ...), `now`, `crash`, the triggers `every` and `tick`, and the handlers `clock` `random` `Id` `net` `store` `tasks` |

`foreign engine "clock.now"` names a meaning the toolchain gives (`src/crates/ir/src/native.rs`), never a call into another language.

## Limits

- What of this runs in a printed program, and in which language: [the status](../../docs/idea/README.md#what-runs), form by form.
- Every use of a member is checked against its row in `members.slg`. A member that is listed and not built is `E-UNSUPPORTED` where it is used.

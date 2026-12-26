# `kernel`

Words and values for code that runs without an operating system below it. `use kernel;` gives the words of [`vocab.slg`](vocab.slg) by their names and the values of [`contract.slg`](contract.slg) as `kernel.Bitmap[...]`.

| Word | Means |
|---|---|
| `@mmio(addr) layout Uart(@ro rbr: u8, @wo @at(0) thr: u8, @ro @at(5) lsr: u8)` | a device at that address: its registers, where each stands behind it, and who may use it how; a name that begins with `_` only takes room |
| `Uart.lsr.read()`, `Uart.thr.write(x)` | one access, in a `machine` body of a rule. Behind the first nothing in the rule may fail (`E-PLACE-UNDO`) |
| `@uses(Uart.read, Uart.write)` | the effects of the two |
| `Uart.lsr = 0x20;`, `@given(Uart.lsr -> 0x20)`, `Uart.writes` | in a test: what the device puts into a register, and every write so far, as names and numbers. In a `Trace` a device may change what can be read before each call |
| `@on(irq(5))` | offered from `embedded` (`use embedded.irq;`): that interrupt calls the rule |
| `irq.off`, `cpu.tlb` | in `@uses`: interrupts are off when the rule is called; it changes how addresses are translated |

| Value | Is |
|---|---|
| `Addr` | where a byte stands, a `u64` |
| `Bitmap[n]` | a set of the numbers below `n`, a bit for each: `test` `count`, and the rules `set` `clear` |
| `Ring[T, n]` | `n` places between one writer and one reader that never wait for each other: the rules `push` (fails `Full`) and `pop` (fails `Empty`). Both ends count to `2n` and go on at 0; a law beside those over a ring says so, or traces start at rings that no program makes (`tests/main.slg`) |

The suite is `spec-lang test libs/kernel/tests`.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- The engine runs all of it. `Bitmap` and `Ring` are printed in every language, a device in every test project as what its registers hold and what was written. No app has a device and no chip has seen this library yet.
- One core runs, one step after the other, in the engine and in every check of a printed program. That the orders in `Ring` are enough on a chip that reorders is `assumed`.
- A register is a `u8` to `u64`, or one with a sign: its bits are for a [`layout` in memory](../storage/README.md#layout) of the same size to take apart.
- Nothing asks yet whether interrupts are off where a rule says `irq.off`.
- Of an `n` that is no multiple of 64, `Bitmap` has more bits than numbers, and a mark on one past `n` is not refused.

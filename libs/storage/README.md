# `storage`

What is written and what is on the disk are two things, and a page is bytes that stand somewhere. `use storage;` gives the kinds `log`, a sequence that is only added to, and `layout`, a record that says where each of its bytes stands.

## `layout`

```slg
use storage;

@size(8B)
layout Entry(present: Bit, write: Bit, _: Bits[10], frame: Bits[40], _: Bits[12]);

layout Cell(klen: u16, vlen: u16, key: Bytes[klen], value: Bytes[vlen], rest: Rest);

law an_entry_comes_back(e: Entry) =
  Entry.decode(e.encode()) == e and e.encode().size == 8;

test a_cell_in_its_bytes = {
  let c = Cell(1, vlen: 2, key: b"k", value: b"vw", rest: b"");
  assert c.encode() == b"\x01\x00\x02\x00kvw";
  Cell.decode(b"\x01\x00\x02\x00kv") -> fail BadLayout;
}
```

The fields stand one behind the other, without a gap. `x.encode()` gives the bytes, `Entry.decode(b)` takes them back; it fails `BadLayout` on another length and on a part that is no value of its type, and never reads past the end.

| A field | In a value | Its bytes |
|---|---|---|
| `u8` to `u64`, `i8` to `i64` | the same | lowest first; with `@endian(big)` on the layout, highest first |
| `Bool` | the same | one, 0 or 1 |
| `Bit`, `Bits[n]`, `n` to 64 | `Bool`, `0..=2^n - 1` | shared with the ones beside it, from the lowest bit on, with `@endian(big)` from the highest; a run of them fills whole bytes, 8 at most before one ends |
| `Bytes[n]` | the same | those |
| `Array[T, n]`, another layout | the same | those of its parts |
| `Bytes[n]`, `Array[T, n]`, `n` a field before | `Bytes`, `List[T]` | as many as that field says |
| `Rest`, the last | `Bytes` | what is left |
| `T where claim` | the same | those of a `T` |
| a name that begins with `_` | none | written as 0, not looked at |

`@size(8KiB)` says what the parts come to, and `@at(12)` where one stands: a build that comes to another number is refused (`E-LAYOUT`). Where parts say how large others are, a record always comes to what it says: they change together, `p.with(nslots: 2, slots: [7, 9], heap: ..)`, or it is `E-CLAIM`.

## `log`

```slg
use storage;

type Record = Put(tx: Int, key: Text) | Commit(tx: Int);

log Wal(record: Record);

state told: Set[Int];

rule commit(tx: Int) = {
  Wal.push(Commit(tx));
  Wal.sync();
  told.insert(tx);
}

law a_told_commit_is_on_the_disk(t: Trace[commit | Wal.power_off]) =
  t.states.all(w => w.told.all(tx => w.Wal.synced.any(it.record == Commit(tx))));
```

Without `Wal.sync();` that law breaks after one call.

| Word | Is |
|---|---|
| `log Wal(..)` | the type of one entry, and the parts below |
| `Wal.push(..)` | adds an entry, and answers how many there are |
| `Wal.sync()` | when it returns, every entry is on the disk |
| `Wal.synced`, `Wal.tail` | the entries on the disk, and those on their way: two states, for laws and guards |
| `Wal.rows()` | both, in order |
| `Wal.power_off(more)` | the power goes; the disk got to the first `more` entries of the tail, and the rest is gone. In a trace, `more` is tried from 0 to 9 |

What survives a cut is always a beginning of what was written, never a sequence with a gap. A log on a real disk owes that to a checksum on each entry: an entry that was torn, or that came after one that is missing, is not read.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- A cut takes the tail of the log and nothing else. The other states of a program stay as they are, so a rule that plays the restart works them out again itself, and no law here notices one that forgets to.
- `sync` does not fail here. On Linux [one that failed may have dropped what it was asked to write](https://wiki.postgresql.org/wiki/Fsync_Errors), and the next can succeed all the same, so a real log must not simply try again.
- `crash` in a trace stops the program and takes nothing from a log: what a process has written outlives it.
- `Pages[P]` and `@durable` of [29](../../docs/idea/29-first-vocabularies.md#storage) are not here, nor is a runtime that writes a file.

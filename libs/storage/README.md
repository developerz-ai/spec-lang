# `storage`

What is written and what is on the disk are two things. `use storage;` gives the kind `log`, a sequence that is only added to:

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

## Limits

- A cut takes the tail of the log and nothing else. The other states of a program stay as they are, so a rule that plays the restart works them out again itself, and no law here notices one that forgets to.
- `sync` does not fail here. On Linux [one that failed may have dropped what it was asked to write](https://wiki.postgresql.org/wiki/Fsync_Errors), and the next can succeed all the same, so a real log must not simply try again.
- `crash` in a trace stops the program and takes nothing from a log: what a process has written outlives it.
- `Pages[P]`, `layout` and `@durable` of [29](../../docs/idea/29-first-vocabularies.md#storage) are not here, nor is a runtime that writes a file.

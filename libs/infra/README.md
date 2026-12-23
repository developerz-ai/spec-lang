# `infra`

What a program runs on, declared so that a rehearsal goes wrong before the real thing does. `use infra;` gives the kind `database`, its notes, and a cloud to rehearse in:

```slg
use infra;

@region(eu)
@encrypted
@backup(every: 1h, keep: 30d)
database Orders(engine: Engine = postgres, disk: Int = 100GiB);

@on(every(7d))
task restore_drill() = {
  let copy = Orders.restore(Latest);
  Orders.destroy(copy);
  assert copy.age <= 1h;
}

test a_spoilt_backup_is_found = {
  clock.advance(1h);
  infra.spoil(Orders.name, at: 1h);
  restore_drill() -> fail Unreadable;
}
```

| Word | Is |
|---|---|
| `database Orders(..)` | the type of its settings, `Orders()`, and the parts below |
| `@backup(every:, keep:)` | a backup at every multiple of `every`; `keep` is at least `every`, or the program is refused |
| `@region(eu)` `@encrypted` | what `Orders.plan` says of it |
| `Orders.plan` | a `Plan`: name, region, encrypted, schedule. A law about all databases of a program reads these |
| `Orders.back_up` | the rule that the clock calls. An app names it: `app Storage(rules: [Orders.back_up, ..])` |
| `Orders.backups` | the backups that were asked for and are not too old |
| `Orders.restore(Latest)`, `(By(t))` | a `Copy` of the newest backup, or of the newest from no later than `t`: `from`, `age`, `holds`. Fails `NoBackup`, `Unreadable`, `Unreachable` |
| `Orders.destroy(copy)` | ends the copy, which costs money until then |

A program knows that it asked for a backup, and never whether it is any good: `Orders.backups` grows all the same when the cloud keeps rubbish. Reading back is what tells, so a drill is a task and not a comment.

## The cloud of a test

It remembers what happened, in order, and answers from that alone ([`contract.slg`](contract.slg)), so its laws are laws of functions ([suite](tests/cloud.slg)).

| In a test | Does |
|---|---|
| `infra.hold(Orders.name, what: "..")` | what the database holds from here on |
| `infra.spoil(Orders.name, at: 1h)` | the backup of that time is no good |
| `infra.copies` | the copies nobody destroyed |
| `net.drop(1)`, `net.duplicate(1)` | loses or repeats a call to the cloud, as of any handler |

## Limits

- What a database holds is one text, enough to tell one backup from another. Its rows are not here.
- An answer that is lost after a copy was made leaves the copy. The next restore of the same backup takes it up.
- `@region`, `@encrypted`, `engine` and `disk` are said and not rehearsed: a law can read them, no test can break them.
- A simulated cloud shows that the logic is right, not the account: quotas and drift are only in the real one. There is no runtime for one yet.
- The engine runs it. The printers refuse a task and the words of a library.

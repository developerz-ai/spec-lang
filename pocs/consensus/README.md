# consensus: the specification is the program

Servers that agree on one log although messages are late, overtaken, lost or delivered twice and servers stop at any time. It is Raft, from its paper and its author's dissertation, in [`src/raft/`](src/raft/). The five guarantees of the paper's figure 3 are its laws, word for word, and `spec-lang test` asks them of random histories.

## The source

```text
src/raft/model.slg     what a server keeps, what servers say to each other, what a log says of itself
src/raft/server.slg    one server: time out, hear a message, append, change the cluster. Pure functions
src/raft/cluster.slg   the world: five servers, the network, and the moves that can happen to them
src/raft/laws.slg      figure 3
src/raft/wire.slg      a message as a line of text, and back
src/raft/node.slg      one server as a program of its own
src/raft/tests/        figure 8 and the published counterexample as stories; each clause of figure 2 as an example
libs/peer/             a library of this proof: a program that stays and answers lines
mistakes/              known mistakes, each a change of one line, for the laws to catch
```

A rule of the paper stands beside its section:

```slg
@why("one vote in a term, first come, first served (§5.2), and only for a log at least as up to date as mine (§5.4.1)")
fn vote(me: ServerNo, s: Server, asks: ServerNo, last: Place, timely: Bool) -> Turn = {
  let yes = timely and (s.kept.vote else asks) == asks and up_to_date(last, mine: end(s.kept.log));
  let now = if yes then s.with(kept: s.kept.with(vote: Some(asks))) else s;
  return answer(me, s: now, to: asks, says: Vote(yes));
}
```

The network and the crashes are no test harness beside the program. They are moves, so a trace is one history:

```slg
pub type Move =
  TimeOut(no: ServerNo)
  | Ask(at: ServerNo, value: Value)
  | Change(at: ServerNo, who: ServerNo)
  | Beat(at: ServerNo)
  | Deliver(n: Pick, keep: Bool)
  | Lose(n: Pick)
  | Restart(no: ServerNo);
```

A late or overtaken message is one that is not delivered yet, a message that comes twice is delivered and kept, a server that is down for long is one that nothing happens to.

## What is left out

| Left out | Why it may be |
|---|---|
| snapshots (§7) | they bound a log's size; no guarantee of figure 3 speaks of that |
| clients that repeat a request, reads without an entry (§8) | they concern what a client may conclude, not whether servers agree |
| clocks: how long to wait, how far apart (§5.6) | figure 3 must hold whatever the clocks do, so a time-out may happen at any moment. Without clocks nothing here says that a leader is ever found |
| the empty entry a leader begins its term with (§8), the step down of a leader that left the cluster (D§4.2.2), servers that disturb (D§4.2.3) | they are about availability |
| a first entry that is given | every log begins with the entry that says who founded the cluster, so none is empty and no index needs a special case |

Taken in: the change of the cluster by one server at a time (D§4.1), with the correction its author published after the dissertation.

## Limits

- Sampled, not proven: `spec-lang test` draws histories. What it does not find is not shown to be absent.
- Safety only. That a leader is found, and that a value asked for is agreed on, is not claimed.
- Five servers at most, values from 0 to 9.

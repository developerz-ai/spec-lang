# consensus: the specification is the program

Servers that agree on one log although messages are late, overtaken, lost or delivered twice and servers stop at any time. It is Raft, from its paper and its author's dissertation, written once in [`src/raft/`](src/raft/). The five guarantees of the paper's figure 3 are its laws, word for word. `spec-lang test` asks them of random histories, and `spec-lang build` prints the same source as Rust, TypeScript, Ruby and C++: four processes, one a language, elect a leader and agree.

![The page: five servers with their terms and logs after 21 moves. S1 has committed an entry of an older term, S3 leads in a later one without it, and the guarantee that breaks stands below in the words of the paper](page.png)

```bash
bin/consensus run             # four servers, one a language, while the network and kill -9 try to stop them
bin/consensus show figure_8   # the history that breaks a law when one line is wrong, move by move
bin/consensus page            # the same as a page, for all thirteen planted mistakes; prints where it is
bin/check                     # the gate
bin/regen                     # prints gen/ again from src/
```

`run` and `<backend>` need the programs built: `bin/check apps`, or `gen/<backend>/bin/build`.

## The source

```text
src/raft/model.slg     what a server keeps, what servers say to each other, what a log says of itself
src/raft/server.slg    one server: time out, hear a message, append, change the cluster. Pure functions
src/raft/cluster.slg   the world: five servers, the network, and the moves that can happen to them
src/raft/laws.slg      figure 3
src/raft/wire.slg      a message as a line of text, and back
src/raft/node.slg      one server as a program of its own
src/raft/tests/        figure 8 and the published counterexample as stories, each clause of figure 2 and each move as an example,
                       and random histories that begin in the middle of those stories
libs/peer/             a library of this proof: a program that stays and answers lines
mistakes/              thirteen known mistakes, each a change of one line, with a history that shows it
vectors/               answers known from the paper: figures 2, 7 and 8, and the correction of 2015
scripts/               what a person sees: the network, the terminal, the page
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

## The laws and the mistakes

Each mistake is one line of `src/` changed ([`mistakes/table.json`](mistakes/table.json) has the line). How it was measured stands under the table.

| Law | Planted mistake | Right is | Found by the law, of 5 seeds | Its history |
|---|---|---|---|---|
| `election_safety` | a server that stops forgets whom it voted for, and votes again in the same term (`vote_forgotten`) | §5.2, figure 2: updated on stable storage before responding | 2 | [9 calls](mistakes/vote_forgotten.txt), as printed |
| `election_safety` | a server that stops comes back with its log alone (`term_forgotten`) | figure 2: currentTerm is stored | 5 | [4 calls](mistakes/term_forgotten.txt), as printed |
| `election_safety` | a server votes for everybody who asks (`two_votes`) | §5.2: first come, first served | 5 | [8 calls](mistakes/two_votes.txt), as printed |
| `election_safety` | a candidate counts the votes of an election it lost (`stale_vote`) | §5.1: an answer of a past term says nothing | 2 | [11 calls](mistakes/stale_vote.txt), as printed |
| `leader_append_only` | a leader puts a client's value after what is committed, not at the end of its log (`overwrite`) | §5.3: a leader never overwrites its log | 5 | [3 calls](mistakes/overwrite.txt), as printed |
| `log_matching` | a follower looks whether its log is long enough, not whether it agrees (`gap`) | §5.3: the consistency check | 3 | [17 calls](mistakes/gap.txt), as printed |
| `leader_completeness` | half of the cluster is enough (`half`) | §5.2: a majority | 5 | [7 calls](mistakes/half.txt), as printed |
| `leader_completeness` | a vote for a candidate with an older log (`older_log`) | §5.4.1: the election restriction | 5 | [5 calls](mistakes/older_log.txt), as printed |
| `leader_completeness` | a leader commits an entry of an older term because a majority holds it (`figure_8`) | §5.4.2, figure 8 | 0 | [10 calls](mistakes/figure_8.txt), worked out from the literature |
| `leader_completeness` | a follower takes the entries of a leader whose term is over (`stale_append`) | §5.1: a request with a stale term is refused | 2 | [15 calls](mistakes/stale_append.txt), as printed |
| `leader_completeness` | a late message that shows less cuts off what a later one brought (`cut_always`) | figure 2, AppendEntries 3 and 4: delete only when an entry conflicts | 5 | [6 calls](mistakes/cut_always.txt), as printed |
| `leader_completeness` | a second change of the cluster before the first is committed (`two_changes`) | D§4.1: one change at a time | 2 | [9 calls](mistakes/two_changes.txt), as printed |
| `leader_completeness` | a new leader changes the cluster before it has committed anything of its own (`early_change`) | the bug its author published on raft-dev in July 2015 | 0 | [11 calls](mistakes/early_change.txt), worked out from the literature |

"Found by the law" counts seeds 0 to 4 of `spec-lang test src raft.laws.<law> --seed <n>`, at the default 200 traces of 40 steps. All five laws hold for the program as it is on each of them. "As printed" is the shortest history that one of the five prints with the mistake planted; the first line of its file is the command. Every mistake is also noticed by an example or a story in `src/raft/tests/`, which `bin/check planted` asks, and which is how `figure_8` and `early_change` are caught.

`state_machine_safety`, the fifth, is broken by `overwrite` on seeds 0 to 9, and so are the two properties of `src/raft/tests/middle.slg`. Three mistakes more are about what stands beside the paper, and have no history: a line of `wire.slg` that loses an entry (`entry_lost`), one that is taken in another spelling (`any_spelling`), and a world that is written down before the step and not after it (`seen_too_early`).

What it printed for a server that comes back without its term (`term_forgotten`): four calls, and two leaders in term 1.

```text
TimeOut(1), arrivals: [87, 28]
Restart(2), arrivals: [74]
Restart(1), arrivals: [42]
TimeOut(2), arrivals: [2, 82, 82]
```

`bin/consensus show term_forgotten` replays it with the servers and the messages under way. The gate replays all thirteen: each breaks its law in the program with the mistake, and none in the program without it.

## Four processes

`bin/consensus run` starts one process for each language and connects them by pipes. Lines are late by up to four turns, 15% are lost and 15% come twice. Servers 1 to 3 found the cluster, server 4 is let in while it runs, and whoever leads is stopped by `kill -9` twice and comes back 20 turns later with its file. It ends when the network calms down and all four hold the same log, all of it committed.

What the shell does: it carries lines, counts turns, draws what is lost, and stops processes. It reads two words of a line, `append` and `yes`, to know that a clock starts again (§5.2). Who leads, who votes and what is committed it does not know.

`bin/consensus run --check` then asks all four programs every line that any server was asked, in every life it had, and wants the same answers. With seed 1 that is 1298 lines.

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

- Sampled, not proven: `spec-lang test` draws histories. No law finds `figure_8` or `early_change` on any of the five seeds; examples that tell their story do, and so does a property that starts in the middle of it, on some seeds. A mistake nobody planted may be as well hidden.
- Safety only. That a leader is found, and that a value asked for is agreed on, is not claimed. `run` shows it for its seeds.
- Five servers at most, values from 0 to 9.
- `run` counts turns, not milliseconds, and stops a process between two lines, never while it writes. The store's own care for that is the `cli` library's.
- Every line reads and writes the whole store. This is a proof about agreement, not a database.

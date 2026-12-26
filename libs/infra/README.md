# `infra`

What a program runs on, declared so that a rehearsal goes wrong before the real thing does. `use infra;` gives three kinds, `database`, `service` and `network`, and a cloud and a cluster to rehearse in.

## A database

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

## A service and a network

```slg
use infra;

@replicas(least: 2, most: 20)
@scale(percent: 70)
@carries(100)
@ready(notice: 10s, start: 20s)
service Api(image: Text = "api");

network Edge = [("internet", "gateway"), ("gateway", Api.name), (Api.name, "postgres")];

law no_direct_db =
  Edge.paths("internet", to: "postgres").all(Api.name in it);

@given(Cluster(nodes: 3, load: 500))
test a_node_is_lost = {
  cluster.kill(node: 1);
  clock.advance(1min);
  assert Api.failing(over: 1min) < 10%;
}
```

| Word | Is |
|---|---|
| `@replicas(least:, most:)` | the bounds of how many run |
| `@scale(percent: 70)` | as many as keep each at 70% of what it can carry, by the [formula of the Kubernetes autoscaler](https://kubernetes.io/docs/concepts/workloads/autoscaling/horizontal-pod-autoscale/); without it, 100% |
| `@carries(100)` | the requests one of them answers in a second |
| `@ready(notice:, start:)` | how long a dead one is still asked, and how long after that another one answers |
| `@drain(30s)` | how long one that has to go may take to end what it has begun; without it, what is under way is lost |
| `@slo(availability: 99.9%, over: 30d)` | the promise to whoever asks: that share of the requests of any such span is answered |
| `@cpu(least:, most:)` `@memory(least:, most:)` | said for the cluster, which finds a node with that much to spare; nothing in a test changes with them |
| `Api.pods()` | how many run under the load of now |
| `Api.failing(over: 1min)` | the share of the requests of that span that nobody answered: those a dead one was asked, and those the living could not carry |
| `Api.holds_slo()` | whether the span that ends now is as `@slo` promises |
| `network Edge = [(a, b), ..]` | who may call whom. What it does not name is denied |
| `Edge.paths(a, to: b)` | each way from one to the other that passes nobody twice |

An app names what goes on the cluster: `app Shop(services: [Api], networks: [Edge]);`.

A test says how large the cluster is and what it bears, `@given(Cluster(nodes: 3, load: 500))`, and takes a node away: `cluster.kill(node: 1)` is a node that dies, `cluster.retire(node: 1)` one that is taken away on purpose, for repair or for a new version. The one that dies is asked until somebody notices, and ends nothing. The other is not asked any more, and ends what it has begun as far as `@drain` lets it. `Cluster(.., takes: 2s)` says how long a request takes, or there is nothing under way to lose. The pods are dealt to the nodes in turn, those of a lost node to the nodes that are left.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- A program can call `infra.expire` and the other steps of a `database` itself, and take away backups that `keep` still keeps, while `backups` goes on naming them. This is going to be closed before a runtime comes, as [`http`](../http/README.md#how-a-call-leaves) has it: use what `@backup`, `restore` and `destroy` do.
- What a database holds is one text, enough to tell one backup from another. Its rows are not here.
- An answer that is lost after a copy was made leaves the copy. The next restore of the same backup takes it up.
- `@region`, `@encrypted`, `engine` and `disk` are said and not rehearsed: a law can read them, no test can break them.
- The load of a cluster does not change within a test, and is dealt evenly to all that are asked. The number of pods follows it at once: the autoscaler's tolerance and its waiting are not here, nor is a node that comes back.
- `notice` and `start` are the author's numbers. By default Kubernetes calls a silent node lost after [50 seconds](https://kubernetes.io/docs/reference/node/node-status/). A rehearsal is as good as these numbers.
- A pod that has to go is not asked from that moment on. In Kubernetes [load balancers do not use it for regular traffic any more](https://kubernetes.io/docs/concepts/workloads/pods/pod-termination/), and the time until each of them knows is not in this model. Without `@drain` a pod here ends nothing, where Kubernetes [waits 30 seconds](https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle/) and then kills it.
- Every request takes the same time. Nothing here measures a latency, so `@slo` promises none.
- A simulated cloud shows that the logic is right, not the account: quotas and drift are only in the real one. There is no runtime for one yet.

# Domain tour

> **Design.** The programs named in [`green.txt`](../../scripts/programs/green.txt) run in the engine, and the gate keeps them so; each of the others uses a form [the status](README.md#what-runs) lists as refused, or a library that does not exist. `bin/programs` says how far each gets. One short program per domain, to show what one declaration shape covers and where it stops.

Every program is rules over state, plus tasks where it must wait on the outside ([card](01-language-card.md)). A domain adds kinds, notes and effects through `use`; it never adds grammar. Each program below parses. Kinds, notes and library names that are not on the card (`database`, `plant`, `@sync`) are **proposals** for that vocabulary; their rules live in [09](09-vocabularies.md).

Three questions per domain: what is **derived** (never written), what stays **foreign** (reached by contract, evidence `assumed`), and what is **hard**. No backend for the targets named here exists.

Longer programs are in [24](24-examples.md): [seats](24-examples.md#seats-pure-logic-scenarios-laws), [todo](24-examples.md#todo-a-web-feature), [movement](24-examples.md#game-movement), [k8s service](24-examples.md#kubernetes-service), [PID](24-examples.md#pid-controller), [page allocator](24-examples.md#kernel-page-allocator), [B-tree + WAL](24-examples.md#b-tree-page-and-wal), [webhooks](24-examples.md#webhooks-tasks-retries-signing), [rate limiter](24-examples.md#rate-limiter-a-window-that-slides), [shopping cart](24-examples.md#shopping-cart-stock-that-is-held), [feature flag](24-examples.md#feature-flag-a-rollout-that-never-takes-back), [audit log](24-examples.md#audit-log-a-change-shows), [leader lease](24-examples.md#leader-lease-one-at-a-time). Games are covered in [13](13-games.md), kernels and databases in [14](14-systems.md).

## Web: pay for an order

```slg
use web;
use http;
use payments;

type Status = Open | Paying | Paid | Refused | Unsettled;

entity Order(owner: Id[User], total: Money[USD] where self > 0USD, status: Status = Open);

event paying(order: Id[Order]);

fn owns(by: Id[User], order: Order) -> Bool = order.owner == by;

@edge(Open -> Paying, via: pay, by: owns)
@edge(Paying -> Paid, via: settle)
@edge(Paying -> Refused, via: settle)
@edge(Paying -> Unsettled, via: give_up)
flow OrderLife(at: Order.status);

@why("only the owner pays, and only once")
@on(http.post("/orders/pay"))
@access(owns(by, Order[id]))
@uses(Order[id].write, paying.emit)
@guard(Order[id].status == Open else Closed)
pub rule pay(by: Id[User], id: Id[Order]) = {
  Order[id].status = Paying;
  paying.emit(id);
}

@idempotent(order)
@uses(Order[order].write)
@guard(Order[order].status == Paying else Closed)
rule settle(order: Id[Order], ok: Bool) = {
  Order[order].status = if ok then Paid else Refused;
}

@uses(Order[order].write)
@guard(Order[order].status == Paying else Closed)
rule give_up(order: Id[Order]) = {
  Order[order].status = Unsettled;
}

@on(paying)
@retry(5, backoff: 2s, on: Unreachable, exhausted: give_up)
@idempotent(order)
task charge(order: Id[Order]) = {
  let o = Order[order];
  let reply = payments.charge(o.owner, amount: o.total, key: "{order}");
  settle(order, ok: reply.accepted);
}

const ana: Id[User] = Id(1);

const bob: Id[User] = Id(2);

test paid_once_though_the_answer_is_lost = {
  let lamp = Order.add(ana, total: 20USD);
  net.drop(2);
  pay(bob, id: lamp) -> fail NotFound;
  pay(ana, id: lamp);
  tasks.drain();
  assert Order[lamp].status == Paid and payments.taken == Map("{lamp}" -> 20USD);
  pay(ana, id: lamp) -> fail Closed;
}

test nobody_answers = {
  let lamp = Order.add(ana, total: 20USD);
  net.drop(5);
  pay(ana, id: lamp);
  tasks.drain();
  assert Order[lamp].status == Unsettled;
}
```

`@retry` repeats every step of a try that failed, and `settle` changes what its own guard asks about. Without `@idempotent(order)` the program is refused (`E-OPEN`): a second `settle` would fail `Closed`. As the task stands nothing comes after `settle`, so no try follows it; with a receipt sent after it, one lost letter is enough ([`vocab-web-order`](../../src/corpus/vocab-web-order/shop.slg)).

| | |
|---|---|
| Derived | table, migration, route, client, outbox, resumable task, contract tests |
| Foreign | the payment provider |
| Hard | exactly once is `assumed`: it rests on the provider honouring `key`. `Unsettled` is honest: after the last try nobody knows whether money moved, and a person must ask |

## Mobile: record a run offline

```slg
use mobile;
use crdt;

type Point(at: Time, lat: -90_000_000..=90_000_000, lon: -180_000_000..=180_000_000);  // millionths of a degree

@access(owner -> all)
@sync(on: online, merge: merge)
entity Run(owner: Id[User], @pii points: Set[Point] = Set());

fn merge(a: Run, b: Run) -> Run = a.with(points: crdt.union(a.points, b.points));

@on(location.update(every: 5s))
@permission(location, why: "draw your route")
@uses(Run[id].write)
pub rule record(id: Id[Run], p: Point) = { Run[id].points.insert(p); }

law merge_commutes(a: Run, b: Run) = merge(a, b).points == merge(b, a).points;
```

| | |
|---|---|
| Derived | local store, outbox, permission prompt text, background mode declaration, Swift and Kotlin models |
| Foreign | map views, sensors, push services |
| Hard | the operating system may stop background work; `every: 5s` is a request. Merges with deletes need more than a set union |

## Desktop: undo

```slg
use desktop;
use text;

type Edit(at: Int where self >= 0, old: Text, new: Text);
state page: Text = "";
state done: List[Edit] = [];

fn apply(t: Text, e: Edit) -> Text = text.splice(t, at: e.at, cut: e.old.size, add: e.new);
fn invert(e: Edit) -> Edit = Edit(e.at, old: e.new, new: e.old);

@guard(e.at <= page.size and text.slice(page, at: e.at, size: e.old.size) == e.old else Conflict)
rule change(e: Edit) = { page = apply(page, e); done.push(e); }

@on(key("ctrl+z"))
@guard(done.size > 0 else NothingToUndo)
rule undo() = {
  let e = done.last else fail NothingToUndo;
  page = apply(page, invert(e));
  done = done.take(done.size - 1);
}

law undo_restores(t: Text, e: Edit) =
  e.at <= t.size and text.slice(t, at: e.at, size: e.old.size) == e.old implies apply(apply(t, e), invert(e)) == t;
```

| | |
|---|---|
| Derived | menu entry, shortcut per platform, crash-safe document state |
| Foreign | native widgets, file dialogs, accessibility trees |
| Hard | platform feel. Text positions mean code points here; editors also need grapheme clusters |

## Devops: a database that proves its backups

```slg
use infra;

@region(eu)
@encrypted
@backup(every: 1h, keep: 30d)
database Orders(engine: Engine = postgres, disk: Int = 100GiB);

@on(every(7d))
@within(2h)
task restore_drill() = {
  let copy = Orders.restore(Latest) else fail RestoreFailed;
  Orders.destroy(copy);
  assert copy.age <= 1h;
}

@given(Orders.backups -> [])
test drill_fails_without_backups = {
  restore_drill() -> fail RestoreFailed;
}

test drill_reads_one_back = {
  clock.advance(1h);
  restore_drill();
  assert infra.copies.size == 0;
}

@target(terraform.aws)
app Storage(rules: [Orders.back_up, restore_drill]);
```

| | |
|---|---|
| Derived | Terraform, the schedule of `@backup`, a plan to review |
| Foreign | the cloud provider |
| Hard | a simulated cloud proves the logic, not the account. Drift and quotas appear only in the real one |

## Embedded: debounce a button

```slg
use embedded;

state last: Time = 0s;
state presses: 0..=255 = 0;

@on(irq(5))
@alloc(none)
@within(10us)
rule button() = {
  let t = now();
  if t - last >= 20ms { presses = (presses + 1).min(255); }
  last = t;
}

@given(clock.at(1s))
test bounce_counts_once = {
  button();
  clock.advance(5ms);
  button();
  assert presses == 1;
}

@target(cortex_m0)
app Panel(rules: [button]);
```

| | |
|---|---|
| Derived | vector entry, critical section around shared state, integer width from the range |
| Foreign | vendor peripheral drivers |
| Hard | `@within(10us)` needs a timing model of the chip; without one it is `assumed` or measured on hardware |

## Robotics: slow down near obstacles

```slg
use control;

type Drive(speed: Float[m/s], turn: Float[rad/s]);

fn speed(clear: Float[m]) -> Float[m/s] =
  if clear < 0.5m then 0[m/s] else if clear < 2m then 0.3[m/s] else 1[m/s];

@period(20ms)
@within(5ms)
controller Follow(clear: Float[m], bearing: Float[rad]) -> Drive =
  Drive(speed(clear), turn: bearing.clamp(-1rad, hi: 1rad) / 1s);

law closer_is_never_faster(a: 0m..=10m, b: 0m..=10m) = a <= b implies speed(a) <= speed(b);

@target(ros2)
app Rover(rules: [Follow.sample]);
```

| | |
|---|---|
| Derived | node, topics, timer, units check, replay of recorded runs |
| Foreign | perception, localisation, motor firmware |
| Hard | the law covers `speed`, not the room. Lidar error and braking distance need a plant model, and that model is `assumed` |

A robot's loop is a [`controller`](../../libs/control/README.md) like any other, so it takes no words of its own. `Follow.sample` is the rule that a platform calls once a period. It runs in the engine, which states `@within` and measures nothing; no platform is built.

## Data and ML: promote a model only if it is better

```slg
use ml;

type Label = Good | Bad;

@split(by: user, train: 80%, test: 20%)
dataset Reviews(user: Id[User], @pii text: Text, label: Label);

state reviews: List[Reviews];
state live: Option[Model[Text, Label]];

@uses(gpu.run)
task train(d: Data[Reviews], seed: Int) -> Model[Text, Label] = foreign python "train.py#fit";

fn score(m: Model[Text, Label]) -> Decimal =
  accuracy(m, on: Reviews.test(reviews).map(r => Example(r.text, label: r.label)));

@uses(live.write, reviews.read)
@guard(live.is(none) or score(m) >= score(live else m) + 1% else NotBetter)
pub rule promote(m: Model[Text, Label]) = { live = Some(m); }

law no_user_in_both(rows: List[Reviews]) =
  Reviews.train(rows).rows.all(a => Reviews.test(rows).all(b => a.user != b.user));
```

| | |
|---|---|
| Derived | split, lineage of data and seed, promotion gate, label flow of `@pii` |
| Foreign | the training loop and its kernels |
| Hard | accuracy is `sampled`, never `proven`; repeated promotions against one test set overfit it |

## Scientific: a pendulum

```slg
use science.cos;
use science.sin;
use science.solve;
use science.verlet;

const G: Float[m/s²] = 9.81[m/s²];

type Pendulum(angle: Float[rad], length: 0.5m..=2m, rate: Float[rad/s] = 0[rad/s]);

@why("angle' = rate, rate' = -(G / length) * sin(angle)")
fn swung(p: Pendulum, dt: Time) -> Pendulum = verlet(
  p,
  kick: (a, d) => a.with(rate: a.rate - G / a.length * sin(a.angle) * 1rad * d),
  drift: (a, d) => a.with(angle: a.angle + a.rate * d),
  dt: dt,
);

fn energy(p: Pendulum) -> Float[J/kg] =
  (p.rate * p.length / 1rad)^2 / 2 + G * p.length * (1 - cos(p.angle));

law energy_holds(a: 0.1rad..=1rad, l: 0.5m..=2m) = {
  let start = Pendulum(a, length: l);
  let near = energy(start) ± 0.1%;
  return solve(start, method: (p, dt) => swung(p, dt: dt), step: 10ms, span: 10s)
    .all(energy(it) in near);
}
```

| | |
|---|---|
| Derived | solver loop, unit check, vectorised backend, parameter sweep |
| Foreign | BLAS, stiff solvers, meshers |
| Hard | the claim is a tolerance, `sampled` at 100 pendulums of 1,000 steps each. A stiff system or a million particles want a solver made for them |

[`libs/science`](../../libs/science/README.md) has the solver and the waves. The method takes the motion as two functions, what the forces do to the speeds and what the speeds do to the places, because it needs them apart.

## Distributed: a lease with fencing

```slg
type Lease(holder: Id[Node], token: Int = 0, until: Time = 0s);
state lease: Lease = Lease(Id(0));
state accepted: Int = 0;
state value: Text = "";
const a: Id[Node] = Id(1);
const b: Id[Node] = Id(2);

@guard(now() >= lease.until else Held)
rule acquire(node: Id[Node]) -> Int = {
  lease = Lease(node, token: lease.token + 1, until: now() + 10s);
  return lease.token;
}

@guard(token >= accepted else Stale)
rule write(token: Int, v: Text) = { accepted = token; value = v; }

law never_goes_back(t: Trace[acquire | write | crash]) =
  t.steps.all(it.after.accepted >= it.before.accepted);

@given(clock.at(0s))
test late_holder_is_refused = {
  acquire(a) -> 1;
  clock.advance(10s);
  acquire(b) -> 2;
  write(2, v: "new");
  write(1, v: "old") -> fail Stale;
}
```

| | |
|---|---|
| Derived | RPC types, message encoding, partition and crash schedules for traces |
| Foreign | the consensus store that makes `lease` one place |
| Hard | exploration is `bounded(k)`. Clock skew breaks the lease, not the fence: `accepted` is what keeps it safe |

## Compiler pass: fold constants

```slg
type Expr = Lit(n: Int) | Var(name: Text) | Add(a: Expr, b: Expr) | Mul(a: Expr, b: Expr);

fn eval(e: Expr, env: Map[Text, Int]) -> Int = match e {
  Lit(n) => n;
  Var(name) => env[name] else 0;
  Add(a, b) => eval(a, env) + eval(b, env);
  Mul(a, b) => eval(a, env) * eval(b, env);
}

fn simplify(e: Expr) -> Expr = match e {
  Add(a, b) => plus(simplify(a), b: simplify(b));
  Mul(a, b) => times(simplify(a), b: simplify(b));
  _ => e;
}

fn plus(a: Expr, b: Expr) -> Expr = match (a, b) {
  (Lit(x), Lit(y)) => Lit(x + y);
  (Lit(0), _) => b;
  (_, Lit(0)) => a;
  _ => Add(a, b: b);
}

fn times(a: Expr, b: Expr) -> Expr = match (a, b) {
  (Lit(x), Lit(y)) => Lit(x * y);
  (Lit(1), _) => b;
  (_, Lit(1)) => a;
  _ => Mul(a, b: b);
}

law meaning_kept(e: Expr, env: Map[Text, Int]) = eval(simplify(e), env) == eval(e, env);
```

| | |
|---|---|
| Derived | generators for `Expr`, shrinking to the smallest wrong program |
| Foreign | object formats, linkers |
| Hard | proving `meaning_kept` needs induction over `Expr`; until a prover does it, it is `sampled` |

## CLI: count errors in a log

```slg
use cli;
use fs;

@on(cli("top-errors"))
@uses(fs.read, out.write)
@fails(Unreadable)
pub task top(file: Path, n: 1..=100 = 10) = {
  let errors = fs.read(file).split("\n").filter(it.starts_with("ERROR "));
  for e in errors.group_by(it).entries.sort((-it.value.size, it.key)).take(n) {
    out.line("{e.value.size} {e.key}");
  }
}

@given(Files(Map("a.log" -> "ERROR x\nok\nERROR y\nERROR x")))
test counts_and_sorts = {
  top("a.log");
  assert out.text == "2 ERROR x\n1 ERROR y\n";
}
```

| | |
|---|---|
| Derived | flag parsing, `--help`, `--json`, exit code per error, a dry run from handlers |
| Foreign | other programs it calls |
| Hard | startup time of the chosen backend; streaming files larger than memory is an open choice (`E-OPEN`) |

## Limits

- The language's designer wrote these. They show reach; whether models write it well is the trial in [02](02-syntax.md).
- Of the programs that do not run, parsing is the only check that ran. Their types, units and laws were reviewed by eye.
- The short ones flatter the language: most of a real mobile or desktop app is platform behaviour that stays foreign. [12](12-frameworks.md) and [19](19-density-and-experiments.md) say how the share is to be measured.
- Each vocabulary needs its own card, and a model pays for reading it. Eleven domains mean eleven taxes.

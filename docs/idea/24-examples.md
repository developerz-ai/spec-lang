# Examples

> **Design.** The programs named in [`green.txt`](../../scripts/programs/green.txt) run in the engine, and the gate keeps them so. Each of the others uses a form [the status](README.md#what-runs) lists as refused, or a library that does not exist: it parses with the [grammar](25-grammar.md), and its types, names and meaning are unchecked.

## Seats: pure logic, scenarios, laws

```slg
type Seat = Free | Held(by: Id[User], until: Time) | Sold(to: Id[User]);
type SeatNo = 1..=200;
state seats: Map[SeatNo, Seat];
const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);

@pre(base >= 0USD)
@post(0USD <= result <= base)
@cases((100USD, false, 3d) -> 100USD, (100USD, false, 30d) -> 90USD, (100USD, true, 30d) -> 72USD)
fn price(base: Money[USD], vip: Bool, early: Time) -> Money[USD] =
  (base * (if vip then 80% else 100%) * (if early >= 14d then 90% else 100%)).round(half_even);

fn open(s: Seat, t: Time) -> Bool = match s {
  Free => true;
  Held(_, until) => t >= until;
  Sold(_) => false;
}

@why("a buyer gets ten minutes to pay")
@uses(seats[n].write, clock.read)
@guard(open(seats[n], now()) else Taken)
pub rule hold(by: Id[User], n: SeatNo) -> Time = {
  let until = now() + 10min;
  seats[n] = Held(by, until);
  return until;
}

@uses(seats[n].write, clock.read)
@guard(seats[n].is(Held(by, until)) and now() < until else NotHeld)
pub rule buy(by: Id[User], n: SeatNo) = { seats[n] = Sold(by); }

@why("a hold that ran out goes back on sale without waiting for a buyer")
@uses(seats.write, clock.read)
@guard(seats[n].is(Held(_, until)) and now() >= until else NotLapsed)
rule release(n: SeatNo) = { seats[n] = Free; }

law sold_is_final(t: Trace[hold | buy | release], n: SeatNo) =
  t.steps.all(it.before[n].is(Sold(_)) implies it.after[n] == it.before[n]);

law vip_never_pays_more(b: Money[USD] where self >= 0USD, e: Time) =
  price(b, true, e) <= price(b, false, e);

@given(clock.at(0s), seats[1] -> Free)
test ana_holds = {
  hold(ana, 1) -> 10min;
  hold(bob, 1) -> fail Taken;
}

@why("a seat nobody paid for goes back on sale")
@given(ana_holds)
test unpaid_hold_lapses = {
  clock.advance(10min);
  buy(ana, 1) -> fail NotHeld;
  hold(bob, 1) -> 20min;
  seats[1] -> Held(bob, 20min);
}

@given(ana_holds)
test lapsed_hold_is_released = {
  release(1) -> fail NotLapsed;
  clock.advance(10min);
  release(1);
  seats[1] -> Free;
}
```

## Todo: a web feature

```slg
use web;

@why("a user tracks only their own work")
@tenant(owner)
@index(owner, done, due)
@access(owner -> all)
entity Task(
  owner: Id[User],
  @pii title: Text[1..=200],
  due: Option[Date] = none,
  done: Bool = false,
);

@access(by in User)
@uses(Task[Id.fresh()].write, random.read)
pub rule create(by: Id[User], title: Text[1..=200], due: Option[Date] = none) -> Id[Task] =
  Task.add(by, title: title, due: due);

@access(Task[id].owner == by)
@uses(Task[id].write)
@post(result.done)
pub rule complete(by: Id[User], id: Id[Task]) -> Task = {
  Task[id].done = true;
  return Task[id];
}

@live
@page(20)
pub query mine(by: Id[User]) -> List[Task] =
  Task.values.filter(it.owner == by and not it.done).sort(it.due);

@why("what can be pressed; who pressed it is never a part of it")
type Act = Create(title: Text, due: Option[Date]) | Complete(id: Id[Task]);

@why("does what was pressed, for whoever the session says it was")
@access(by in User)
@fails(NoTitle)
@uses(Task.write, random.read)
pub rule press(by: Id[User], act: Act) = {
  match act {
    Create(title, due) => {
      if not (title.size in 1..=200) { fail NoTitle; }
      create(by, title: title, due: due);
    }
    Complete(id) => { complete(by, id: id); }
  }
}

@at("/")
@access(by in User)
page Dashboard(by: Id[User], tasks: List[Task] = mine(by)) -> View[Act] = Column([
  Heading("Today"),
  Form("Add", press: Create("", due: none)),
  if tasks == [] then Words("Nothing due")
    else Column(tasks.map(Check(it.title, on: it.done, press: Complete(it.id)))),
]);

const ana: Id[User] = Id(1);

const bob: Id[User] = Id(2);

test ana_works_through_her_page = {
  press(ana, act: Create("milk", due: none));
  let milk = mine(ana).first.id;
  assert web.acts(Dashboard(ana)) == [Create("", due: none), Complete(milk)];
  press(ana, act: Complete(milk));
  assert mine(ana) == [];
}

@why("bob's page does not show it, and that protects nothing: the rule does")
test nobody_presses_for_another = {
  let milk = create(ana, title: "milk");
  assert not (Complete(milk) in web.acts(Dashboard(bob)));
  press(bob, act: Complete(milk)) -> fail NotFound;
  assert not Task[milk].done;
}

test what_is_gone_is_refused_by_name = {
  press(ana, act: Complete(Id(9))) -> fail NotFound;
  press(ana, act: Create("", due: none)) -> fail NoTitle;
}

@target(ultimate)
app Todo(rules: [press], pages: [Dashboard]);
```

A page is a value ([015](../decisions/015-a-page-is-a-value.md)), and so is what is pressed on it. A page that hides a button protects nothing: a client can send any `Act`. So `press` is given who pressed by the session, and the rule it calls asks for itself.

What laws over presses are for: take the line with `NoTitle` out, and the law of every entity, that a new row changes no other, finds it. On its way it presses `Create("")`, which breaks the claim of `create`: whoever sends the form empty would meet a crash and no answer.

Refused today: `@tenant`, and `User`, which the program does not declare. Without the first, and with `@access(true)` in place of `by in User`, its tests and laws pass in the engine. No target prints `@post`; without it, and with `Time` for `Date`, the program runs as Rust, TypeScript, Ruby and C++ too: [`vocab-web-todo`](../../src/corpus/vocab-web-todo/todo.slg).

## Webhooks: tasks, retries, signing

```slg
use web;
use http;
use errors;
use jobs;
use postly.orgs;
use postly.posts;

const CAP: Int = 10;
const DISABLE_AFTER: Int = 10;
const TOPIC: Text = "post.published";
const HOOK: Url = url"https://hooks.example.com/postly/1";

@why("where an org hears about its posts: a handful of receivers, never a broadcast list")
@tenant(org)
@index(org, created)
entity Endpoint(
  org: Id[orgs.Org],
  url: Url,
  @secret secret: Token,
  disabled: Option[Text[1..=200]] = none,
  created: Time,
);

@why("every attempt is a fact: appended, never updated")
@tenant(org)
@append
@unique(endpoint, seq)
@index(org, endpoint, seq)
entity Delivery(
  org: Id[orgs.Org],
  @cascade endpoint: Id[Endpoint],
  seq: Int where self >= 1,
  webhook: Text[1..=80],
  event: Text[1..=128],
  topic: Text[1..=80],
  attempt: Int,
  ok: Bool,
  status: Option[Int] = none,
  took: Time,
  error: Option[Text[1..=500]] = none,
  streak: Int,
  at: Time,
);

type Issued(id: Id[Endpoint], url: Url, secret: Token);
type Announced(id: Id[posts.Post], slug: Text, title: Text, at: Option[Time]);

@status(409)
@fix("remove(org: {org}, id) as the org's owner frees a slot")
error LimitReached(org: Id[orgs.Org], limit: Int) =
  "org {org} already has {limit} webhook endpoints, the most one org may register";

@status(422)
@fix("add(org, url: 'https://hooks.example.com/postly'): a public https receiver, http only locally")
error UrlRefused(reason: Text) = "the webhook receiver URL {reason}";

@status(404)
@fix("list the org's endpoints and pass one of their ids")
error NotFound(id: Id[Endpoint]) = "no webhook endpoint {id} in the acting member's org";

fn administers(by: Id[orgs.Member], org: Id[orgs.Org]) -> Bool = foreign ts "@postly/core#mayAdministerOrg";

@why("a URL the delivery screen refuses would dead-letter every publication and never be disabled")
@fails(UrlRefused)
fn screen(url: Url, local: Bool) -> Url = {
  let kind = net.kind(url.host);
  if url.scheme != "https" and not (url.scheme == "http" and local) {
    fail UrlRefused("is {url.scheme}: a signed delivery goes over https");
  }
  if url.host.split(".").last == "localhost" { fail UrlRefused("names this machine"); }
  if kind != Public and kind != Name {
    fail UrlRefused("is a {kind} address, a delivery only opens a public one");
  }
  return url;
}

@why("the secret is answered here once and never readable again, so no agent surface")
@uses(Endpoint.write, random.read, clock.read, env.read)
@access(administers(by, org) else Forbidden)
@guard(Endpoint.values.filter(it.org == org).size < CAP else LimitReached(org, CAP))
@fails(UrlRefused)
@reveals(secret)
pub rule add(by: Id[orgs.Member], org: Id[orgs.Org], url: Url) -> Issued = {
  let ok = screen(url, local: env.local);
  let secret = random.token();
  let id = Endpoint.add(org, url: ok, secret: secret, created: now());
  return Issued(id, url: ok, secret: secret);
}

@why("revoking is the only remedy for a leaked secret")
@uses(Endpoint.write)
@access(administers(by, org) else Forbidden)
@guard(id in Endpoint and Endpoint[id].org == org else NotFound(id))
pub rule remove(by: Id[orgs.Member], org: Id[orgs.Org], id: Id[Endpoint]) -> Id[Endpoint] = {
  Endpoint.remove(id);
  return id;
}

query live(org: Id[orgs.Org]) -> List[Id[Endpoint]] =
  Endpoint.values.filter(it.org == org and it.disabled == none).sort(it.created).map(it.id);

@why("announced in the publisher's own commit: a rolled-back publish tells nobody")
@on(posts.published)
@uses(Endpoint.read, posts.Post.read)
rule announce(post: Id[posts.Post]) = {
  for e in live(posts.Post[post].org) { deliver.start(post, endpoint: e); }
}

type Outcome = Answered(status: Int) | Failed(error: Text);

fn delivered(o: Outcome) -> Bool = match o {
  Answered(status) => status < 300;
  Failed(_) => false;
}

@why("retry and disabling are facts about one endpoint, so one delivery is one task")
@retry(8, backoff: exponential, on: Unreachable)
@within(30s)
@idempotent((post, endpoint))
@uses(http.call, clock.read, Endpoint.read, posts.Post.read)
@fails(Unreachable)
task deliver(post: Id[posts.Post], endpoint: Id[Endpoint]) = {
  if not (endpoint in Endpoint) { return; }
  let e = Endpoint[endpoint];
  let p = posts.Post[post];
  if e.disabled != none or p.status != posts.Published { return; }
  let body = Announced(p.id, slug: p.slug, title: p.title, at: p.published_at);
  let began = now();
  let out = match try_call(http.call(e.url, topic: TOPIC, sign: e.secret, body: body)) {
    Ok(reply) => Answered(reply.status);
    Err(x) => Failed(x.text);
  }
  record(e.id, post: post, attempt: run.attempt, out: out, took: now() - began);
  if not delivered(out) { fail Unreachable; }
}

@why("the streak is stored on the row, so the next attempt reads one row, not the history")
@idempotent((endpoint, post, attempt))
@uses(Delivery.write, Endpoint.write, clock.read)
rule record(endpoint: Id[Endpoint], post: Id[posts.Post], attempt: Int, out: Outcome, took: Time) -> Int = {
  if not (endpoint in Endpoint) { return 0; }
  let e = Endpoint[endpoint];
  let mine = Delivery.values.filter(it.endpoint == e.id).sort(it.seq);
  let streak = if delivered(out) then 0 else (mine.last.streak else 0) + 1;
  let status = match out { Answered(n) => Some(n); Failed(_) => none; }
  let error = match out { Answered(_) => none; Failed(text) => Some(text.take(500)); }
  Delivery.add(
    e.org, endpoint: e.id, seq: mine.size + 1, webhook: "deliver", event: post.text,
    topic: TOPIC, attempt: attempt, ok: delivered(out), status: status, took: took, error: error,
    streak: streak, at: now(),
  );
  if streak >= DISABLE_AFTER and e.disabled == none {
    Endpoint[e.id].disabled = Some("{streak} consecutive failures");
  }
  return streak;
}

law cap_holds(t: Trace[add | remove], org: Id[orgs.Org]) =
  t.states.all(s => s.Endpoint.values.filter(it.org == org).size <= CAP);

law seq_counts_from_one(t: Trace[deliver | record], e: Id[Endpoint]) =
  t.states.all(s => s.Delivery.values.filter(it.endpoint == e).sort(it.seq).map(it.seq) == (1..=s.Delivery.values.filter(it.endpoint == e).size).list);

@given(orgs.seeded)
test refuses_unroutable = {
  for u in [url"http://169.254.169.254/latest/meta-data/", url"https://10.0.0.7/hooks", url"https://[::1]/hooks", url"https://localhost/hooks"] {
    add(orgs.ada, org: orgs.acme, url: u) -> fail UrlRefused;
  }
  assert Endpoint.size == 0;
}

@given(orgs.seeded)
test eleventh_is_refused = {
  for n in 1..=CAP { add(orgs.ada, org: orgs.acme, url: HOOK); }
  add(orgs.ada, org: orgs.acme, url: HOOK) -> fail LimitReached;
  assert Endpoint.size == CAP;
}

@given(orgs.seeded)
test revoke = {
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  remove(orgs.bruno, org: orgs.acme, id: e.id) -> fail Forbidden;
  remove(orgs.mara, org: orgs.tinta, id: e.id) -> fail NotFound;
  remove(orgs.ada, org: orgs.acme, id: e.id) -> e.id;
  assert not (e.id in Endpoint);
  remove(orgs.ada, org: orgs.acme, id: e.id) -> fail NotFound;
}

@given(orgs.seeded)
test only_an_administrator_registers = {
  add(orgs.bruno, org: orgs.acme, url: HOOK) -> fail Forbidden;
}

@given(orgs.seeded, posts.one_published, http.reply(503))
test streak_counts_then_resets = {
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  for i in 1..=2 { deliver(posts.hello, endpoint: e.id) -> fail Unreachable; }
  http.reply(200);
  deliver(posts.hello, endpoint: e.id);
  assert Delivery.values.sort(it.seq).map(it.streak) == [1, 2, 0];
}

@given(orgs.seeded, posts.one_published, http.reply(503))
test disables_once_and_stops_sending = {
  let e = add(orgs.ada, org: orgs.acme, url: HOOK);
  for i in 1..=DISABLE_AFTER { deliver(posts.hello, endpoint: e.id) -> fail Unreachable; }
  assert Endpoint[e.id].disabled == Some("{DISABLE_AFTER} consecutive failures");
  deliver(posts.hello, endpoint: e.id);
  assert http.calls.size == DISABLE_AFTER;
}

@given(orgs.seeded, posts.one_draft, http.reply(200))
test publish_delivers_signed_to_live_endpoints = {
  let a = add(orgs.ada, org: orgs.acme, url: HOOK);
  let b = add(orgs.ada, org: orgs.acme, url: url"https://hooks.example.com/postly/2");
  for i in 1..=DISABLE_AFTER { record(b.id, post: posts.hello, attempt: i, out: Failed("gone"), took: 1s); }
  posts.publish(orgs.ada, id: posts.draft);
  tasks.drain();
  assert http.calls.map(it.url) == [HOOK];
  assert http.calls.first.topic == TOPIC;
  assert http.calls.first.verifies(a.secret);
  assert http.calls.first.body.id == posts.draft;
}

@target(ultimate)
app Webhooks(rules: [add, remove, announce, deliver], http: [add, remove]);
```

## Game movement

```slg
use game;

component Pos(x: Float[m], y: Float[m]);
component Vel(x: Float[m/s] = 0[m/s], y: Float[m/s] = 0[m/s]);
component Grounded(on: Bool);

const GRAVITY: Float[m/s²] = 9.81[m/s²];
const STEP: Float[s] = 1[s] / 60;
const ball: Id[Entity] = Id(1);

@on(tick(60Hz))
@within(0.5ms, per: 10_000)
@alloc(none)
@post(pos.y >= 0m)
system movement(pos: mut Pos, vel: mut Vel, g: Grounded) = {
  if not g.on { vel.y = vel.y - GRAVITY * STEP; }
  pos.x = pos.x + vel.x * STEP;
  pos.y = (pos.y + vel.y * STEP).max(0m);
}

law no_tunnelling(t: Trace[movement]) = t.states.all(s => s.Pos.values.all(it.y >= 0m));

@given(Pos[ball] -> Pos(0m, y: 10m), Vel[ball] -> Vel(), Grounded[ball] -> Grounded(false))
test falls_one_second = {
  for _ in 1..=60 { movement(); }
  assert Pos[ball].y in 5.01m ± 0.1m;
}
```

A place is its two fields and each is moved by itself, because `+` on a record would be a second meaning of `+` that a reader has to look up ([03](03-types-and-claims.md#limits)). A thing in the world is an `Id[Entity]`, and what it is made of are the components that have a row for it, so a test gives the rows and asks for them like those of any map.

What is noted on a system holds for each thing it is done to ([`libs/game`](../../libs/game/README.md)): `@post` and `@alloc(none)` are checked, and `@within(0.5ms, per: 10_000)` is stated: ten thousand things take no longer than that together.

## Kubernetes service

```slg
use infra;

@replicas(least: 2, most: 20)
@scale(percent: 70)
@carries(100)
@cpu(least: 0.25, most: 1.0)
@memory(least: 256MiB, most: 512MiB)
@ready(notice: 10s, start: 20s)
@drain(30s)
@slo(availability: 99.9%, over: 30d)
service Api(image: Text = "api", @secret db: Url, port: 1..=65_535 = 8080);

network Edge = [("internet", "gateway"), ("gateway", Api.name), (Api.name, "postgres")];

law no_direct_db =
  Edge.paths("internet", to: "postgres").all(Api.name in it);

@given(Cluster(nodes: 3, load: 500))
test survives_node_loss = {
  assert Api.pods() == 8;
  cluster.kill(node: 1);
  clock.advance(60s);
  assert Api.failing(over: 60s) == 6.25%;
  assert Api.failing(over: 50s) == 0%;
  assert Api.holds_slo();
}

@why("a new version of the machine: what is under way there is ended first")
@given(Cluster(nodes: 3, load: 500, takes: 2s))
test nobody_notices_a_node_that_is_retired = {
  clock.advance(60s);
  cluster.retire(node: 1);
  clock.advance(60s);
  assert Api.failing(over: 2min) == 0%;
}

@target(k8s)
app Shop(services: [Api], networks: [Edge]);
```

What a lost node costs is easy to guess wrong. `Api.failing(over: 60s) < 0.1%` looks modest, and it is false: three of eight pods stood on that node, and until somebody notices, after 10 s, they are asked and do not answer. That is 37.5% of the requests for 10 s, 6.25% of the minute. To get under 0.1% a dead pod has to be noticed within 160 ms, or a pod may be one of 167, each on a node of its own.

A node that is taken away on purpose is another matter: nobody asks its pods any more, and `@drain` lets them end what they have begun. One that dies ends nothing.

A month may bear it all the same: `@slo` promises 99.9% of thirty days, which leaves 43 minutes in which nobody is answered. Nothing here measures a latency, so none is promised. `@cpu` and `@memory` are said for the cluster and change nothing in a test.

## PID controller

```slg
use control;

type Duty = -100%..=100%;
const KP: Float[s/rad] = 0.004[s/rad];
const KI: Float[1/rad] = 0.06[1/rad];
const KD: Float[s²/rad] = 0.00001[s²/rad];

type Memory(i: Float[rad] = 0rad, last: Float[rad/s] = 0[rad/s]);

@why("the motor must not overshoot into the end stop")
@period(10ms)
@within(200us)
@alloc(none)
controller Speed(
  want: Float[rad/s],
  measured: Float[rad/s],
  temp: Float[K],
  m: Memory = Memory(),
) -> (Duty, Memory) = {
  if temp > 80°C { return (0%, Memory()); }
  let dt = Speed.period;
  let e = want - measured;
  let u = KP * e + KI * m.i + KD * (e - m.last) / dt;
  let out = u.clamp(-100%, hi: 100%);
  return (out, Memory(if out == u then m.i + e * dt else m.i, last: e));
}

type Motor(
  k: 280[rad/s]..=320[rad/s],
  tau: 40ms..=60ms,
  w: Float[rad/s] = 0[rad/s],
  temp: Float[K] = 293K,
  duty: Duty = 0%,
);

@why("w' = (k * duty - w) / tau")
fn turning(m: Motor) -> Float[rad/s²] = (m.k * m.duty - m.w) / m.tau;

fn run(motor: Motor, want: Float[rad/s]) -> List[control.Sample[Motor]] = control.simulate(
  motor,
  memory: Memory(),
  control: (p, m) => Speed(want, measured: p.w, temp: p.temp, m: m),
  act: (p, duty) => p.with(duty: duty),
  slope: p => turning(p),
  along: (p, d, dt) => p.with(w: p.w + d * dt),
  every: Speed.period,
  span: 2s,
);

law settles(k: 280[rad/s]..=320[rad/s], tau: 40ms..=60ms, r: 1[rad/s]..=250[rad/s]) =
  run(Motor(k: k, tau: tau), want: r).all(it.at < 1s or it.plant.w in r ± 2%);

law no_overshoot(k: 280[rad/s]..=320[rad/s], tau: 40ms..=60ms, r: 0[rad/s]..=250[rad/s]) =
  run(Motor(k: k, tau: tau), want: r).all(it.plant.w <= r * 101%);

law hot_is_off(r: 0[rad/s]..=250[rad/s], w: 0[rad/s]..=320[rad/s], temp: 354K..=500K) =
  Speed(r, measured: w, temp: temp, m: Memory()) == (0%, Memory());

@target(cortex_m4)
app Drive(rules: [Speed.sample]);
```

What the controller remembers is a value: it is given a `Memory` and gives the next one back, so a law can run it. A `mut` parameter would need a place to lend, and a law has none. `k` and `tau` are parameters of the laws, so each holds for every motor of the series and a counterexample names the motor. `settles` starts at 1 rad/s, because 2% of the smallest set points is less than a `Float` can tell apart. That a hot motor gets no current is a branch of the controller, where a law sees it.

`Speed.sample` is the rule that a platform calls once a period; it keeps the memory in between ([`libs/control`](../../libs/control/README.md)). All of this runs in the engine, where `@alloc(none)` is checked and `@within` is stated: nothing there measures it, and no printer has a Cortex-M4.

## Kernel page allocator

```slg
use kernel;

const FRAMES: Int = 128;                                   // a multiple of 64, or the last word hands out more
type Frame = kernel.Addr where self mod 4KiB == 0;
state used: kernel.Bitmap[FRAMES];

fn frame_at(n: 0..<128) -> Frame = u64(n) * 4KiB;
fn index_of(f: Frame) -> Int = f.div(4KiB, floor).int;

@why("boot CPU only; SMP needs a lock")
@uses(used.write, irq.off)
@fails(OutOfMemory)
@post(not old(used).test(index_of(result)), used.count() == old(used).count() + 1)
@within(2us)
@alloc(none)
pub rule alloc() -> own Frame = machine {
  let word = used.words.position(it != 0xFFFF_FFFF_FFFF_FFFF) else fail OutOfMemory;
  let bit = used.words[word].invert().trailing_zeros();
  used.words[word] = used.words[word] bor (1u64 shl bit);
  return frame_at(word * 64 + bit);
}

@uses(used.write, irq.off)
pub rule release(f: own Frame) = machine { used.clear(index_of(f)); }

law never_shared(t: Trace[alloc | release]) =
  t.states.all(s => s.live(Frame).distinct().size == s.live(Frame).size);

law conserved(t: Trace[alloc | release]) = t.states.all(s => s.used.count() == s.live(Frame).size);

@why("without it a lawful world may hold a frame whose bit is clear, and alloc hands it out again")
law marked(t: Trace[alloc | release]) = t.states.all(s => s.live(Frame).all(f => s.used.test(index_of(f))));
```

## B-tree page and WAL

```slg
use storage;

type TxId = u64;
type PageId = u64;
type Lsn = u64;

@size(8KiB)
@endian(little)
layout Page(
  crc: u32,
  kind: u8 where self in [1, 2],
  _pad: Bytes[1],
  nslots: u16,
  lsn: Lsn,
  slots: Array[u16, nslots],
  heap: Rest,
) {
  fn keys(p: Page) -> List[Bytes] = ?keys;
  fn get(p: Page, key: Bytes) -> Option[Bytes] = ?get;
  fn has_room(p: Page, key: Bytes, value: Bytes) -> Bool = ?has_room;
  rule insert(p: mut Page, key: Bytes, value: Bytes) = ?insert;

  law fits(p: Page) = 16B + p.nslots.int * 2B + p.heap.size == 8KiB;
  law sorted(p: Page) = p.keys() == p.keys().sort(it);
  law codec(p: Page) = decode(encode(p)) == p;
}

type Record = Put(tx: TxId, page: PageId, key: Bytes, value: Bytes) | Commit(tx: TxId);
state wal: Log[Record];
state cache: Map[PageId, Page];
state writers: Map[PageId, Set[TxId]];                    // since the page was last on disk
state acked: Set[TxId];

fn tx_of(r: Record) -> TxId = match r {
  Put(tx, _, _, _) => tx;
  Commit(tx) => tx;
}

fn recover(disk: List[Record]) -> List[Record] = disk.filter(r => Commit(tx_of(r)) in disk);

@uses(wal.write, cache[id].write, writers[id].write)
@guard(cache[id].has_room(key, value) else PageFull)
@post(cache[id].lsn == result, cache[id].get(key) == Some(value))
pub rule put(tx: TxId, id: PageId, key: Bytes, value: Bytes) -> Lsn = {
  wal.push(Put(tx, id, key, value));
  let lsn = u64(wal.size);
  cache[id].insert(key, value);
  cache[id].lsn = lsn;
  writers[id] = (writers[id] else Set()) + Set(tx);
  return lsn;
}

@uses(wal.write, disk.sync, acked.write)
@fails(DiskError)
@post(wal.durable >= result.int)
pub rule commit(tx: TxId) -> Lsn = {
  wal.push(Commit(tx));
  let lsn = u64(wal.size);
  wal.sync();
  acked.insert(tx);
  return lsn;
}

@uses(cache[id].write, writers[id].write, wal.read, acked.read, disk.write)
@guard(cache[id].lsn.int <= wal.durable else WalFirst, (writers[id] else Set()).all(it in acked) else Pinned)
pub rule evict(id: PageId) = machine {
  disk.pwrite(cache[id].encode(), at: id.int * 8KiB);
  cache.remove(id);
  writers.remove(id);
}

law durable(t: Trace[put | commit | evict | crash]) =
  t.states.all(s => s.acked.all(tx => Commit(tx) in recover(s.wal.disk)));
```

## Rate limiter: a window that slides

```slg
const MOST: Int = 5;
const WINDOW: Time = 1min;

state recent: Map[Id[Client], List[Time]];

const ana: Id[Client] = Id(1);
const bob: Id[Client] = Id(2);

fn still_counts(calls: List[Time], at: Time) -> List[Time] = calls.filter(it + WINDOW > at);

@why("a client that asks too often is told so, before it costs anybody anything")
@uses(recent[by].write, clock.read)
@guard(still_counts(recent[by] else [], at: now()).size < MOST else TooMany)
pub rule ask(by: Id[Client]) = {
  recent[by] = still_counts(recent[by] else [], at: now()) + [now()];
}

@why("the window slides: whichever minute somebody looks at, it has no more than five")
law five_in_any_minute(t: Trace[ask], by: Id[Client]) = {
  let let_in = t.steps.filter(it.event.by == by and it.reply.is(Ok(_))).map(it.at);
  return let_in.all(end => let_in.filter(end - WINDOW < it <= end).size <= MOST);
}

@why("nothing is kept that no longer counts, or the list would grow for ever")
law it_forgets(t: Trace[ask]) =
  t.steps.all(s => s.reply.is(Ok(_)) implies s.after[s.event.by].size <= MOST);

@given(clock.at(59s))
test a_full_minute_begins_nothing_anew = {
  for _ in 1..=MOST { ask(ana); }
  ask(ana) -> fail TooMany;
  ask(bob);
  clock.advance(1s);
  ask(ana) -> fail TooMany;
  clock.advance(59s);
  ask(ana);
}
```

Without the line `@guard(still_counts(recent[by] else [], at: now()).size < MOST else TooMany)`, `five_in_any_minute` is false: a sixth call is let through. A counter that starts again every full minute is the usual mistake: it lets ten calls through in two seconds, five before the minute and five after it. The test begins one second before a full minute, so it finds that every time; the random traces of the law find it only with some seeds.

## Shopping cart: stock that is held

```slg
type Count = Int where self >= 1;
type Line(by: Id[User], item: Id[Item]);

state stock: Map[Id[Item], Int where self >= 0];
state carts: Map[Line, Count];
state sold: Map[Id[Item], Count];

const ana: Id[User] = Id(1);
const bob: Id[User] = Id(2);
const lamp: Id[Item] = Id(7);

@why("what lies in a cart is nobody else's to buy")
@uses(stock[item].write, carts[Line(by, item: item)].write)
@guard((stock[item] else 0) >= n else SoldOut)
pub rule put(by: Id[User], item: Id[Item], n: Count) = {
  let line = Line(by, item: item);
  stock[item] = stock[item] - n;
  carts[line] = (carts[line] else 0) + n;
}

@why("what somebody puts back can be bought again")
@uses(stock[item].write, carts[Line(by, item: item)].write)
@guard(Line(by, item: item) in carts else NotInCart)
pub rule put_back(by: Id[User], item: Id[Item]) = {
  let line = Line(by, item: item);
  stock[item] = (stock[item] else 0) + carts[line];
  carts.remove(line);
}

@why("a cart is paid as a whole, and is empty then")
@uses(carts.write, sold.write)
@guard(carts.keys.any(it.by == by) else Empty)
pub rule pay(by: Id[User]) = {
  for e in carts.entries.filter(it.key.by == by) {
    sold[e.key.item] = (sold[e.key.item] else 0) + e.value;
    carts.remove(e.key);
  }
}

@why("each lamp is on the shelf, in one cart or sold: none is lost, and none is there twice")
law every_piece_is_somewhere(t: Trace[put | put_back | pay], item: Id[Item]) =
  t.states
    .map(w => (w.stock[item] else 0)
      + (w.sold[item] else 0)
      + w.carts.entries.filter(it.key.item == item).sum(it.value))
    .distinct().size == 1;

@given(stock -> Map(lamp -> 2))
test the_last_two = {
  put(ana, item: lamp, n: 2);
  put(bob, item: lamp, n: 1) -> fail SoldOut;
  put_back(ana, item: lamp);
  put(bob, item: lamp, n: 1);
  pay(bob);
  pay(bob) -> fail Empty;
  assert stock[lamp] == 1 and sold[lamp] == 1 and carts == Map();
}
```

Without the line `carts.remove(line);`, `every_piece_is_somewhere` is false: what was put back is on the shelf and in the cart. The law says nothing of `put`, `put_back` or `pay`; it counts pieces, so it holds a rule that somebody adds later to the same.

## Feature flag: a rollout that never takes back

```slg
state shares: Map[Text, 0..=100];

@why("a user stands at the same place each time, and at another one for another flag")
fn place(flag: Text, user: Id[User]) -> 0..=99 =
  "{flag} {user}".bytes.fold(7, (n, b) => (n * 31 + b) mod 1_000_003) mod 100;

@why("a flag that nobody knows is off")
fn is_on(flag: Text, user: Id[User]) -> Bool = place(flag, user: user) < (shares[flag] else 0);

@why("more and more users get it, and nobody loses it on the way")
@uses(shares[flag].write)
@guard(to > (shares[flag] else 0) else Narrower)
pub rule widen(flag: Text, to: 0..=100) = {
  shares[flag] = to;
}

@why("when it goes wrong it is off for everybody at once")
@uses(shares[flag].write)
pub rule stop(flag: Text) = {
  shares.remove(flag);
}

law who_has_it_keeps_it(t: Trace[widen], flag: Text, user: Id[User]) =
  t.steps.all(s => place(flag, user: user) < (s.before.shares[flag] else 0) implies
    place(flag, user: user) < (s.after.shares[flag] else 0));

test a_tenth_and_then_everybody = {
  widen("dark", to: 10);
  assert (1..=1000).filter(is_on("dark", user: Id(it))).size in 80..=120;
  widen("dark", to: 5) -> fail Narrower;
  widen("dark", to: 100);
  assert (1..=1000).all(is_on("dark", user: Id(it))) and not is_on("light", user: Id(1));
  stop("dark");
  assert not is_on("dark", user: Id(1));
}
```

Without the line `@guard(to > (shares[flag] else 0) else Narrower)`, `who_has_it_keeps_it` is false. Drawing a random number for each request, as in `random.int(0..=99) < 10`, gives a tenth of the requests the new page and every user both: `place` is a function of the user, and the law could not be written of the other.

## Audit log: a change shows

```slg
type Entry(who: Id[User], did: Text, before: Int);

state log: List[Entry];

const ana: Id[User] = Id(1);

@why("a mark of an entry and, by its `before`, of all that stand before it")
fn mark(e: Entry) -> Int =
  "{e}".bytes.fold(1, (n, b) => (n * 257 + b) mod 2_305_843_009_213_693_951);

fn mark_of(entries: List[Entry]) -> Int = if entries == [] then 0 else mark(entries.last);

fn with_next(entries: List[Entry], who: Id[User], did: Text) -> List[Entry] =
  entries + [Entry(who, did: did, before: mark_of(entries))];

@why("what was done is written down once; the mark is given to somebody who does not keep the log")
@uses(log.write)
pub rule note(by: Id[User], did: Text) -> Int = {
  log = with_next(log, who: by, did: did);
  return mark_of(log);
}

@why("whether this is the log that had this mark")
fn is_whole(entries: List[Entry], seal: Int) -> Bool = {
  if mark_of(entries) != seal { return false; }
  return (0..<entries.size).all(i => entries[i].before == mark_of(entries.take(i)));
}

@why("an entry stays as it is and where it is, whichever rule comes")
law nothing_is_changed(t: Trace[log]) =
  t.steps.all(s => s.after.log.take(s.before.log.size) == s.before.log);

@why("whoever changes an entry behind our back is found out by the mark of the last one")
law a_change_shows(all: List[Text], at: 0..=9, did: Text) = {
  let kept = all.fold([], (entries, x) => with_next(entries, who: ana, did: x));
  let changed = kept.take(at) + kept.drop(at).take(1).map(it.with(did: did)) + kept.drop(at + 1);
  return changed == kept or not is_whole(changed, seal: mark_of(kept));
}

test one_that_is_missing_shows = {
  note(ana, did: "took 10 out");
  let seal = note(ana, did: "locked up");
  assert is_whole(log, seal: seal) and not is_whole(log.drop(1), seal: seal);
}
```

Without the line `if mark_of(entries) != seal { return false; }`, `a_change_shows` is false: nothing stands behind the last entry, so only the mark that somebody else keeps can tell. `mark` finds a mistake and a careless hand. Whoever means harm can work out a text with the same mark; against them it has to be a hash made for that, as SHA-256, which a program reaches as `foreign`.

## Leader lease: one at a time

```slg
const LEASE: Time = 10s;

@why("who leads, from when and until when: whoever has not heard more stops by itself at `until`")
type Lease(node: Id[Node], since: Time, until: Time);

state lease: Lease = Lease(Id(0), since: 0s, until: 0s);
state told: Map[Id[Node], Lease];

const a: Id[Node] = Id(1);
const b: Id[Node] = Id(2);

@why("only when the lease of the last one is over, whether that one has gone or only cannot be heard")
@uses(lease.write, told[node].write, clock.read)
@guard(now() >= lease.until else Led)
pub rule stand(node: Id[Node]) = {
  lease = Lease(node, since: now(), until: now() + LEASE);
  told[node] = lease;
}

@why("whoever leads goes on, if it asks in time")
@uses(lease.write, told[node].write, clock.read)
@guard(lease.node == node and lease.since <= now() < lease.until else Over)
pub rule renew(node: Id[Node]) = {
  lease.until = now() + LEASE;
  told[node] = lease;
}

@why("nobody has to wait for a node that says it goes")
@uses(lease.write, told[node].write, clock.read)
@guard(lease.node == node and lease.since <= now() < lease.until else Over)
pub rule resign(node: Id[Node]) = {
  lease.until = now();
  told.remove(node);
}

law it_ends_after_it_began(t: Trace[stand | renew | resign]) =
  t.states.all(w => w.lease.since <= w.lease.until);

@why("what a node was told before is over when the next one begins, so no two lead at once")
law one_at_a_time(t: Trace[stand | renew | resign]) =
  t.states.all(w => w.told.values.all(it == w.lease or it.until <= w.lease.since));

@given(clock.at(0s))
test the_next_one_waits_for_the_end = {
  stand(a);
  stand(b) -> fail Led;
  clock.advance(9s);
  renew(a);
  clock.advance(9s);
  stand(b) -> fail Led;
  clock.advance(1s);
  stand(b);
  renew(a) -> fail Over;
  resign(b);
  stand(a);
}
```

Without the line `@guard(now() >= lease.until else Led)`, `one_at_a_time` is false: a second node leads while the first still believes it does. `told` is what each node knows by itself, so the law is about nodes that hear nothing any more. It takes the clocks of all of them to run alike; where they do not, what the leader writes needs a [fence](15-domain-tour.md#distributed-a-lease-with-fencing).

## Limits

All designer-written. What [`green.txt`](../../scripts/programs/green.txt) names passes its own tests and laws on the engine, as it stands here; a law is `sampled`, which finds bugs and proves nothing. The others are unchecked, and an example among them may hold a logic error that a test would find at once. Of a line that is said to be missed, the gate tries that one line and no other bug. The page's search and insert are holes. The PID gains were picked with a throwaway Python simulation of the plant that is not in this repo; the controller, the motor and the laws are the corpus program [`vocab-control`](../../src/corpus/vocab-control/runs.slg), where the laws are `sampled`.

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

Refused today: `@tenant`, the types `Date` and `Text[1..=200]`, and `User`, which the program does not declare. With `Time`, a `where` and `@access(true)` in their places its tests and laws pass in the engine. No target prints `@post`; without it the program runs as Rust, TypeScript and Ruby too: [`vocab-web-todo`](../../src/corpus/vocab-web-todo/todo.slg).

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
  created: Instant,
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
  at: Instant,
);

type Issued(id: Id[Endpoint], url: Url, secret: Token);
type Announced(id: Id[posts.Post], slug: Text, title: Text, at: Option[Instant]);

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
  let id = Endpoint.add(org, url: ok, secret: secret, created: clock.instant());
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
  let began = clock.instant();
  let out = match try_call(http.call(e.url, topic: TOPIC, sign: e.secret, body: body)) {
    Ok(reply) => Answered(reply.status);
    Err(x) => Failed(x.text);
  }
  record(e.id, post: post, attempt: run.attempt, out: out, took: clock.instant() - began);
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
    streak: streak, at: clock.instant(),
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

`component` and `system` run ([`libs/game`](../../libs/game/README.md)); `@post`, `@within` with `per:` and `@alloc` on a system do not.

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
@slo(p99(latency) <= 200ms, availability >= 99.9%)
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

`@cpu` and `@memory` are said for the cluster and change nothing in a test. Refused today: `@slo`, because nothing here measures a latency, `Url`, and a size as `256MiB` in a note. Without these the program runs: [`vocab-infra-cluster`](../../src/corpus/vocab-infra-cluster/shop.slg) has the same service.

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
type Frame = Addr where self mod 4KiB == 0;
state used: Bitmap[FRAMES];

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

## Limits

All designer-written. But for the PID controller none has run as it stands, so an example may hold a logic error that a test would find at once. The page's search and insert are holes. The PID gains were picked with a throwaway Python simulation of the plant that is not in this repo; the controller, the motor and the laws are the corpus program [`vocab-control`](../../src/corpus/vocab-control/runs.slg), where the laws are `sampled`.
